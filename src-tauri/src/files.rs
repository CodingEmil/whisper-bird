//! Datei- und Ordner-Transkription im Hintergrund: eine Textdatei pro Aufnahme.

mod output;

use crate::asr::{AsrModel, AsrOptions};
use crate::audio::decode;
use crate::history::NewEntry;
use crate::overlay::{self, Phase as OverlayPhase};
use crate::state::state;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Emitter;
use transcribe_cpp::CancelToken;

#[derive(Clone, Debug, Serialize)]
pub struct FileJob {
    pub id: u64,
    pub path: String,
    pub name: String,
    /// "queued" | "decoding" | "transcribing" | "done" | "error" | "cancelled"
    pub status: &'static str,
    pub progress: f32,
    pub output: Option<String>,
    pub error: Option<String>,
    pub preview: Option<String>,
}

#[derive(Default)]
pub struct FileJobs {
    jobs: Mutex<Vec<FileJob>>,
    queue: Mutex<VecDeque<(u64, Arc<AsrModel>, Option<PathBuf>)>>,
    next_id: AtomicU64,
    running: AtomicBool,
    current: Mutex<Option<(u64, CancelToken, Arc<AtomicBool>)>>,
}

impl FileJobs {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn list(&self) -> Vec<FileJob> {
        self.jobs.lock().unwrap().clone()
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut FileJob)) {
        let snapshot = {
            let mut jobs = self.jobs.lock().unwrap();
            let Some(job) = jobs.iter_mut().find(|j| j.id == id) else { return };
            f(job);
            job.clone()
        };
        let _ = state().app.emit("file-job", &snapshot);
    }

    pub fn cancel(&self, id: u64) {
        self.queue.lock().unwrap().retain(|(q, _, _)| *q != id);
        if let Some((cur, token, flag)) = &*self.current.lock().unwrap() {
            if *cur == id {
                token.cancel();
                flag.store(true, Ordering::SeqCst);
            }
        }
        self.update(id, |j| {
            if j.status != "done" && j.status != "error" {
                j.status = "cancelled";
            }
        });
    }

    /// Der ganze Text eines fertigen Auftrags, aus dessen Textdatei.
    pub fn text(&self, id: u64) -> anyhow::Result<String> {
        let output = self.jobs.lock().unwrap().iter().find(|j| j.id == id).and_then(|j| j.output.clone());
        let output = output.ok_or_else(|| anyhow::anyhow!(crate::i18n::tr("Keine Textdatei vorhanden", "No text file available")))?;
        Ok(std::fs::read_to_string(output)?)
    }

    pub fn clear_finished(&self) {
        self.jobs
            .lock()
            .unwrap()
            .retain(|j| matches!(j.status, "queued" | "decoding" | "transcribing"));
        let _ = state().app.emit("file-jobs-cleared", ());
    }
}

fn collect_media(path: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    let Ok(meta) = path.symlink_metadata() else { return };
    if meta.is_symlink() { return; }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return; } // Reparse Point
    }
    if meta.is_dir() {
        if depth > 4 {
            return;
        }
        if let Ok(entries) = std::fs::read_dir(path) {
            let mut children: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
            children.sort();
            for child in children {
                collect_media(&child, out, depth + 1);
            }
        }
    } else if meta.is_file() && decode::is_media_file(path) {
        out.push(path.to_path_buf());
    }
}

/// Dateien oder Ordner einreihen (Drag & Drop, Dateiauswahl).
pub fn enqueue(paths: Vec<PathBuf>) {
    let st = state();
    // Anbieter vor dem Einreihen festlegen, niemals erst nach dem Dekodieren.
    let model = st.long_asr_model().map(Arc::new);
    let output_dir = st.settings().file_output_dir.map(PathBuf::from);
    let mut files = Vec::new();
    for p in &paths {
        collect_media(p, &mut files, 0);
    }
    let warning = if files.is_empty() {
        Some(crate::i18n::t(&st.settings().ui_language, "no_media"))
    } else {
        model.as_ref().err().map(|e| {
            crate::show_main_window(Some("models"));
            e.to_string()
        })
    };
    if let Some(message) = warning {
        overlay::set_for(2500, OverlayPhase::Warning, Some(message), false);
        if files.is_empty() {
            return;
        }
    }
    let jobs = &st.files;
    for f in files {
        let id = jobs.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let job = FileJob {
            id,
            path: f.display().to_string(),
            name: f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            status: if model.is_ok() { "queued" } else { "error" },
            progress: 0.0,
            output: None,
            error: model.as_ref().err().map(ToString::to_string),
            preview: None,
        };
        let mut queue = jobs.queue.lock().unwrap();
        jobs.jobs.lock().unwrap().push(job.clone());
        if let Ok(model) = &model {
            queue.push_back((id, model.clone(), output_dir.clone()));
        }
        let _ = st.app.emit("file-job", &job);
    }
    if model.is_ok() && !jobs.running.swap(true, Ordering::SeqCst) {
        std::thread::Builder::new()
            .name("file-jobs".into())
            .spawn(worker)
            .ok();
    }
}

fn worker() {
    let st = state();
    loop {
        // cancel() darf keinen Job zwischen Warteschlange und laufendem Auftrag verpassen.
        let mut queue = st.files.queue.lock().unwrap();
        let Some((id, model, output_dir)) = queue.pop_front() else { break };
        let path = match st.files.jobs.lock().unwrap().iter().find(|j| j.id == id) {
            Some(j) => PathBuf::from(&j.path),
            None => continue,
        };
        let token = CancelToken::new();
        let flag = Arc::new(AtomicBool::new(false));
        *st.files.current.lock().unwrap() = Some((id, token.clone(), flag.clone()));
        drop(queue);
        // Eine kaputte Datei, an der ein Decoder abstürzt, darf nicht die ganze Warteschlange anhalten.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            transcribe_one(id, &path, &model, output_dir.as_deref(), &token, &flag)
        }))
        .unwrap_or_else(|_| {
            Err(anyhow::anyhow!(crate::i18n::tr("Die Datei ist beschädigt und nicht lesbar", "The file is damaged and cannot be read")))
        });
        *st.files.current.lock().unwrap() = None;
        match result {
            Ok((output, preview)) => st.files.update(id, |j| {
                j.status = "done";
                j.progress = 1.0;
                j.output = Some(output.display().to_string());
                j.preview = Some(preview);
            }),
            Err(_) if flag.load(Ordering::SeqCst) => st.files.update(id, |j| j.status = "cancelled"),
            Err(e) => {
                log::error!("Datei {} fehlgeschlagen: {e:#}", path.display());
                st.files.update(id, |j| {
                    j.status = "error";
                    j.error = Some(format!("{e:#}"));
                });
            }
        }
    }
    st.files.running.store(false, Ordering::SeqCst);
    st.restore_dictation_model();
    if overlay::current() == OverlayPhase::Files {
        overlay::set_for(900, OverlayPhase::Done, None, false);
    }
    // Neue Jobs während des Abschlusses?
    if !st.files.queue.lock().unwrap().is_empty() && !st.files.running.swap(true, Ordering::SeqCst) {
        std::thread::spawn(worker);
    }
}

/// Die ersten `max` Zeichen, mit „…“ nur, wenn wirklich etwas fehlt.
pub fn preview(text: &str, max: usize) -> String {
    let mut chars = text.chars();
    let start: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() { format!("{} …", start.trim_end()) } else { start }
}

fn show_progress(name: &str, progress: f32) {
    let st = state();
    if !st.dictation.is_busy() && !st.meeting.is_active() {
        overlay::set(OverlayPhase::Files, Some(name.to_string()), false, Some(progress));
    }
}

fn transcribe_one(
    id: u64, path: &Path, model: &AsrModel, output_dir: Option<&Path>, token: &CancelToken, flag: &AtomicBool,
) -> anyhow::Result<(PathBuf, String)> {
    let st = state();
    let s = st.settings();
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    st.files.update(id, |j| j.status = "decoding");
    show_progress(&name, 0.0);
    let mut last = 0.0f32;
    let pcm = decode::decode_file(path, flag, |p| {
        if p - last >= 0.02 {
            last = p;
            st.files.update(id, |j| j.progress = p * 0.2);
            show_progress(&name, p * 0.2);
        }
    })?;
    anyhow::ensure!(!flag.load(Ordering::Acquire), "abgebrochen");
    let duration_ms = pcm.len() as i64 / 16;

    st.files.update(id, |j| j.status = "transcribing");
    st.load_vad()?;
    let language = (s.language != "auto").then(|| s.language.clone());
    let mut last = 0.0f32;
    let parts = st.asr.transcribe_long(
        &pcm,
        &AsrOptions {
            language,
            vocabulary: &s.custom_words,
            cancel: Some(token),
            model: Some(model),
        },
        &mut |p| {
            if p - last >= 0.01 {
                last = p;
                let total = 0.2 + p * 0.8;
                st.files.update(id, |j| j.progress = total);
                show_progress(&name, total);
            }
        },
    )?;
    let paragraphs: Vec<String> = parts
        .iter()
        .map(|p| crate::text::apply_custom_words(&crate::text::clean(&p.text, s.remove_fillers), &s.custom_words))
        .filter(|t| !t.is_empty())
        .collect();
    let text = paragraphs.join("\n\n");

    anyhow::ensure!(!flag.load(Ordering::SeqCst), "abgebrochen");
    let output = output::write(path, output_dir, &text)?;

    let preview = preview(&text, 280);
    if let Ok(entry) = st.history.add(
        NewEntry {
            text: text.clone(),
            raw_text: String::new(),
            source: "file",
            app: name,
            language: s.language.ne("auto").then(|| s.language.clone()),
            duration_ms,
            model: model.label(),
        },
        s.history_limit,
    ) {
        let _ = st.app.emit("history-added", &entry);
    }
    Ok((output, preview))
}

#[cfg(test)]
mod tests {
    use super::preview;

    #[test]
    fn vorschau_kuerzt_nur_bei_bedarf() {
        assert_eq!(preview("Grüße", 5), "Grüße");
        assert_eq!(preview("Grüße aus Köln", 6), "Grüße …");
        assert_eq!(preview("", 5), "");
    }
}
