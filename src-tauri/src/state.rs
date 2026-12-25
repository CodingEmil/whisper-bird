//! Globaler App-Zustand.

use crate::asr::{Asr, AsrModel, Remote};
use crate::catalog::{self, ModelKind};
use crate::downloads::Downloads;
use crate::enhance::Enhancer;
use crate::history::History;
use crate::settings::{self, Settings};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};
use tauri::{AppHandle, Emitter};

pub struct Dirs {
    pub data: PathBuf,
    pub models: PathBuf,
    pub llama: PathBuf,
    pub meetings: PathBuf,
    pub logs: PathBuf,
}

pub struct AppState {
    pub app: AppHandle,
    pub dirs: Dirs,
    settings: RwLock<Settings>,
    pub asr: Asr,
    pub history: History,
    pub downloads: Arc<Downloads>,
    pub enhancer: Enhancer,
    pub dictation: crate::dictation::Dictation,
    pub hotkeys: crate::hotkeys::Hotkeys,
    pub meeting: crate::meeting::Meetings,
    pub files: crate::files::FileJobs,
    pub editmenu: crate::editmenu::EditMenu,
    pub updates: crate::updates::Updates,
}

static STATE: OnceLock<Arc<AppState>> = OnceLock::new();

pub fn state() -> &'static Arc<AppState> {
    STATE.get().expect("AppState nicht initialisiert")
}

pub fn init(app: AppHandle, dirs: Dirs) -> anyhow::Result<&'static Arc<AppState>> {
    for d in [&dirs.data, &dirs.models, &dirs.llama, &dirs.meetings, &dirs.logs] {
        std::fs::create_dir_all(d)?;
    }
    let settings = settings::load(&dirs.data.join("settings.json"));
    crate::i18n::set_language(&settings.ui_language);
    let history = History::open(&dirs.data.join("history.db"))?;
    let enhancer = Enhancer::new(dirs.llama.clone(), dirs.models.clone());
    let updates = crate::updates::Updates::new(app.package_info().version.clone());
    let state = Arc::new(AppState {
        app,
        settings: RwLock::new(settings),
        asr: Asr::default(),
        history,
        downloads: Arc::new(Downloads::default()),
        enhancer,
        dictation: Default::default(),
        hotkeys: Default::default(),
        meeting: Default::default(),
        files: Default::default(),
        editmenu: Default::default(),
        updates,
        dirs,
    });
    let _ = STATE.set(state);
    Ok(STATE.get().unwrap())
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }

    /// Änderung und Speichern bilden eine Einheit. Erst danach Fenster und Dienste informieren.
    pub fn try_update_settings(&self, change: impl FnOnce(&mut Settings) -> anyhow::Result<()>) -> anyhow::Result<(Settings, Settings)> {
        let mut current = self.settings.write().unwrap();
        let previous = settings::commit(&self.dirs.data.join("settings.json"), &mut current, change)?;
        crate::i18n::set_language(&current.ui_language);
        let _ = self.app.emit("settings-changed", &*current);
        Ok((previous, current.clone()))
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) {
        if let Err(e) = self.try_update_settings(|s| { f(s); Ok(()) }) {
            log::error!("Einstellungen konnten nicht gespeichert werden: {e:#}");
            let _ = self.app.emit("settings-error", e.to_string());
        }
    }

    pub fn model_file(&self, id: &str) -> Option<PathBuf> {
        catalog::find(id).map(|m| self.dirs.models.join(m.filename))
    }

    pub fn model_installed(&self, id: &str) -> bool {
        self.model_file(id).map(|p| p.exists()).unwrap_or(false)
    }

    /// Installiertes Modell für die Sprechererkennung, das neuere zuerst.
    pub fn diarize_model(&self) -> Option<PathBuf> {
        [catalog::DIARIZE_MODEL, catalog::DIARIZE_FALLBACK]
            .iter()
            .filter_map(|id| self.model_file(id))
            .find(|p| p.exists())
    }

    /// Spracherkennung mit dieser ID, falls installiert bzw. (remote) eingerichtet.
    fn asr_model(&self, s: &Settings, id: &str) -> Option<AsrModel> {
        if id == settings::REMOTE_ASR_MODEL {
            return (!s.asr_remote_url.is_empty()).then(|| AsrModel {
                id: id.into(),
                path: PathBuf::new(),
                accel: s.accelerator,
                remote: Some(Remote {
                    base_url: s.asr_remote_url.clone(),
                    api_key: s.asr_remote_key.clone(),
                    model: s.asr_remote_model.clone(),
                }),
            });
        }
        let path = self.model_file(id).filter(|p| p.exists())?;
        Some(AsrModel { id: id.into(), path, accel: s.accelerator, remote: None })
    }

    /// Gewähltes Spracherkennungsmodell – oder ein anderes installiertes als Ersatz.
    pub fn usable_asr_model(&self) -> Option<AsrModel> {
        self.dictation_model(&self.settings())
    }

    fn dictation_model(&self, s: &Settings) -> Option<AsrModel> {
        self.asr_model(s, &s.asr_model).or_else(|| {
            catalog::MODELS
                .iter()
                .filter(|m| m.kind == ModelKind::Asr)
                .find_map(|m| self.asr_model(s, m.id))
        })
    }

    /// Lädt das Spracherkennungsmodell (blockierend). Liefert den Namen für den Verlauf.
    pub fn load_asr(&self) -> anyhow::Result<String> {
        let m = self
            .usable_asr_model()
            .ok_or_else(|| anyhow::anyhow!(crate::i18n::t(&self.settings().ui_language, "no_model")))?;
        self.asr.ensure_loaded(&m)?;
        Ok(m.label())
    }

    pub fn long_asr_model(&self) -> anyhow::Result<AsrModel> {
        let s = self.settings();
        select_long_model(&s.meeting_asr_model, || self.dictation_model(&s), |id| self.asr_model(&s, id))
            .ok_or_else(|| {
                let key = if s.meeting_asr_model.is_empty() { "no_model" } else { "meeting_model_missing" };
                anyhow::anyhow!(crate::i18n::t(&s.ui_language, key))
            })
    }

    /// Nach Meeting oder Datei: Das Diktatmodell zurückholen, damit das nächste Diktat schnell startet.
    pub fn restore_dictation_model(&self) {
        if self.meeting.is_active() || self.files.is_running() {
            return;
        }
        if let Err(e) = self.load_asr() {
            log::warn!("Modell konnte nicht geladen werden: {e:#}");
        }
    }

    pub fn load_vad(&self) -> anyhow::Result<()> {
        let path = self
            .model_file(catalog::VAD_MODEL)
            .filter(|p| p.exists())
            .ok_or_else(|| anyhow::anyhow!(crate::i18n::tr(
                "Das Hilfsmodell für Sprechpausen (VAD) fehlt – bitte unter „Modelle“ laden.",
                "The helper model for speech pauses (VAD) is missing – download it under “Models”."
            )))?;
        self.asr.ensure_vad(&path)
    }
}

/// Nur die ausdrückliche Auswahl „Wie beim Diktat“ darf dessen (ggf. externen) Dienst nutzen.
fn select_long_model<T>(id: &str, dictation: impl FnOnce() -> Option<T>, selected: impl FnOnce(&str) -> Option<T>) -> Option<T> {
    if id.is_empty() { dictation() } else { selected(id) }
}

#[cfg(test)]
mod tests {
    use super::select_long_model;

    #[test]
    fn fehlendes_meeting_modell_wechselt_nicht_zu_remote() {
        let select = |id| select_long_model(id, || Some("remote"), |id| match id {
            "remote" => Some("remote"),
            "local" => Some("local"),
            _ => None,
        });
        assert_eq!(select("deleted"), None);
        assert_eq!(select("local"), Some("local"));
        assert_eq!(select("remote"), Some("remote"));
        assert_eq!(select(""), Some("remote"));
    }
}
