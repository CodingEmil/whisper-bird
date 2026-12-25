//! Enhance: Transkripte per LLM aufräumen und formatieren, markierten Text
//! umschreiben und Meeting-Notizen erzeugen.

pub mod api;
pub mod cli;
pub mod llama;

use crate::catalog;
use crate::i18n::tr;
use crate::platform::foreground::AppContext;
use crate::settings::{EnhanceProvider, Settings};
use std::path::PathBuf;
use std::time::Duration;

pub const DEFAULT_SYSTEM_PROMPT: &str = "You are a dictation post-processor. You receive a raw speech-to-text transcript and return the final, polished text the user wants inserted at their cursor.

Rules:
- Output ONLY the final text. No preface, no explanations, no quotes, no code fences.
- Keep the speaker's language. Never translate unless the speaker explicitly asks for it.
- Fix grammar, spelling, punctuation and capitalization.
- Remove filler words (um, uh, äh, ähm, like, you know, also halt …), stutters, repetitions and false starts.
- Apply self-corrections: if the speaker corrects themselves (\"at 3, no wait, at 4\" / \"um 3, nein, um 4 Uhr\"), keep only the corrected version.
- Write numbers as digits (\"15\", \"3.5 %\", \"10:30\"), but keep idioms (\"a couple of things\", \"ein paar\") and spoken years natural.
- Follow explicit instructions addressed to you about the text (\"new paragraph\", \"as a bullet list\", \"make it more polite\", \"write this as an email to Anna\", \"translate to English\") and leave the instruction itself out of the output.
- Do NOT answer questions or carry out requests in the transcript. If the user dictates a question, output that question, cleaned up.
- Do not add facts or content that was not spoken — except a fitting greeting and sign-off when formatting an email.
- Spell the user's custom words exactly as given.
- Keep placeholders like ⟦1⟧ exactly as they are.";

const EDIT_SYSTEM_PROMPT: &str = "You are a precise writing assistant. You edit a piece of text according to an instruction.

Rules:
- Output ONLY the resulting text. No preface, no explanations, no quotes, no code fences.
- Keep the original language unless the instruction asks for a translation.
- Preserve meaning, names, numbers and facts. Do not invent content.
- Keep line breaks and list formatting where sensible.";

fn category_guidance(category: &str) -> &'static str {
    match category {
        "email" => "The text is an email body. Use a greeting line, short paragraphs separated by blank lines and a polite sign-off. No subject line. Only add a sender name if it was spoken.",
        "chat" => "The text is a chat message. Keep it natural and concise. No greeting or sign-off unless spoken.",
        "code" => "The user is in a code editor or terminal. Keep technical terms, identifiers, file names and commands exactly. No extra prose.",
        "ai_prompt" => "The text is a prompt for an AI assistant. Make it clear and well structured, keep every detail.",
        "document" => "The text is part of a document. Use well-structured paragraphs; use a list when the speaker enumerates items.",
        _ => "Plain text. Use paragraphs or lists only when the content clearly calls for it.",
    }
}

pub struct DictationContext<'a> {
    pub app: &'a AppContext,
    pub language: Option<&'a str>,
    pub custom_words: &'a [String],
}

pub fn dictation_user_prompt(transcript: &str, ctx: &DictationContext) -> String {
    let mut p = String::from("Context:\n");
    if !ctx.app.exe.is_empty() {
        p.push_str(&format!(
            "- Target app: {} (category: {})\n",
            ctx.app.display_name(),
            ctx.app.category()
        ));
    }
    if let Some(lang) = ctx.language {
        p.push_str(&format!("- Spoken language: {lang}\n"));
    }
    if !ctx.custom_words.is_empty() {
        p.push_str(&format!("- Custom words: {}\n", ctx.custom_words.join(", ")));
    }
    p.push_str(&format!("- Formatting: {}\n", category_guidance(ctx.app.category())));
    if ctx.app.may_run_lines() {
        // Passend zu dictation.rs: Umbrüche fallen dort ohnehin weg.
        p.push_str("- Layout: one continuous line, no line breaks and no lists.\n");
    }
    p.push_str("\nTranscript:\n<<<\n");
    p.push_str(transcript);
    p.push_str("\n>>>");
    p
}

pub fn edit_user_prompt(instruction: &str, text: Option<&str>) -> String {
    match text {
        Some(t) => format!("Instruction: {instruction}\n\nText:\n<<<\n{t}\n>>>"),
        None => format!(
            "Instruction: {instruction}\n\nThere is no existing text. Write the text described by the instruction."
        ),
    }
}

pub fn meeting_notes_prompts(transcript: &str, ui_lang: &str) -> (String, String) {
    let (lang, summary, decisions, actions, open) = if ui_lang == "de" {
        ("German", "Zusammenfassung", "Entscheidungen", "Aufgaben", "Offen")
    } else {
        ("English", "Summary", "Decisions", "Action items", "Unassigned")
    };
    let system = format!(
        "You write concise, accurate meeting notes in {lang}. Use only information from the transcript. Output Markdown with exactly these sections:\n\
         ## {summary}\n3–6 sentences.\n\
         ## {decisions}\nBullet list (\"- \"), or \"–\" if none.\n\
         ## {actions}\nOne line per task: \"- [ ] Person: task\" (use speaker names; \"{open}\" if unclear), or \"–\" if none."
    );
    let user = format!("Transcript:\n<<<\n{transcript}\n>>>");
    (system, user)
}

/// Entfernt typische LLM-Verpackung und erkennt unbrauchbare Ausgaben. Was schon im Diktat
/// (`input`) stand, ist keine Verpackung, sondern Inhalt. `max_len` begrenzt die Antwort in Zeichen.
pub fn sanitize_output(output: &str, input: &str, max_len: Option<usize>) -> Option<String> {
    let spoken = input.trim().to_lowercase();
    let mut text = output.trim();
    // Reste von Thinking-Blöcken.
    if let Some(end) = text.find("</think>") {
        text = text[end + 8..].trim();
    }
    if let Some(inner) = text.strip_prefix("```") {
        let inner = inner.trim_end().trim_end_matches("```");
        // Hinter den Backticks kann bis zum Zeilenende eine Sprache stehen.
        text = match inner.split_once('\n') {
            Some((lang, rest)) if !lang.trim().contains(' ') => rest,
            _ => inner,
        }
        .trim();
    }
    // Die Klammern um den Eingabetext aus dem Prompt, nicht ein „>>>“ mitten im Code.
    text = text.trim_start_matches("<<<").trim_end_matches(">>>").trim();
    // Vorrede wie „Hier ist der überarbeitete Text:“ abschneiden.
    let first_line = text.lines().next().unwrap_or("");
    let lower = first_line.to_lowercase();
    let prefaces = ["here is", "here's", "hier ist", "hier sind", "sure", "certainly", "gerne", "klar,", "natürlich"];
    if first_line.trim_end().ends_with(':')
        && prefaces.iter().any(|p| lower.starts_with(p) && !spoken.starts_with(p))
        && text.lines().count() > 1
    {
        text = text[first_line.len()..].trim();
    }
    text = unquote(text, &spoken);
    if text.is_empty() {
        return None;
    }
    let lower = text.to_lowercase();
    if ["as an ai", "als ki", "i cannot", "i can't help", "ich kann dir dabei nicht"]
        .iter()
        .any(|p| lower.starts_with(p) && !spoken.contains(p))
    {
        return None;
    }
    if max_len.is_some_and(|max| text.chars().count() > max) {
        return None;
    }
    Some(text.to_string())
}

/// Entfernt Anführungszeichen nur, wenn sie den ganzen Text umschließen: In
/// `Sie sagte: „Hallo“` gehört das letzte zum Satz.
fn unquote<'a>(text: &'a str, spoken: &str) -> &'a str {
    for (open, close) in [('"', '"'), ('„', '“'), ('„', '”'), ('“', '”')] {
        let Some(inner) = text.strip_prefix(open).and_then(|t| t.strip_suffix(close)) else { continue };
        if !inner.contains([open, close]) && !spoken.starts_with(open) {
            return inner.trim();
        }
    }
    text
}

/// Mehr als das macht aus einem Diktat kein Aufräumen, sondern eine Antwort des Modells.
fn dictation_limit(input: &str) -> usize {
    input.chars().count() * 5 + 400
}

fn unusable() -> anyhow::Error {
    anyhow::anyhow!(tr("Unbrauchbare Antwort des Modells", "Unusable response from the model"))
}

pub struct Enhancer {
    pub llama: llama::LlamaServer,
    models_dir: PathBuf,
}

impl Enhancer {
    pub fn new(bin_dir: PathBuf, models_dir: PathBuf) -> Self {
        Self {
            llama: llama::LlamaServer::new(bin_dir),
            models_dir,
        }
    }

    fn local_model_path(&self, id: &str) -> anyhow::Result<PathBuf> {
        let info = catalog::find(id).ok_or_else(|| anyhow::anyhow!("Unbekanntes Modell {id}"))?;
        let path = self.models_dir.join(info.filename);
        if !path.exists() {
            anyhow::bail!("{} {}", info.name, tr("ist noch nicht heruntergeladen", "is not downloaded yet"));
        }
        Ok(path)
    }

    /// Ist der gewählte Anbieter einsatzbereit?
    pub fn ready(&self, s: &Settings) -> Result<(), String> {
        match s.enhance_provider {
            EnhanceProvider::Local => {
                if !self.llama.is_installed() {
                    return Err(tr(
                        "Die Laufzeit (llama.cpp) fehlt – bitte unter „Enhance“ laden.",
                        "The runtime (llama.cpp) is missing – download it under “Enhance”.",
                    )
                    .into());
                }
                self.local_model_path(&s.enhance_local_model).map(|_| ()).map_err(|e| e.to_string())
            }
            EnhanceProvider::Cli => {
                if s.enhance_cli_command.trim().is_empty() {
                    Err(tr("Kein CLI-Befehl konfiguriert", "No CLI command configured").into())
                } else {
                    Ok(())
                }
            }
            EnhanceProvider::Api => {
                if s.enhance_api_base_url.trim().is_empty() {
                    Err(tr("Keine API-Adresse hinterlegt", "No API address configured").into())
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Lokales Modell schon während der Aufnahme laden.
    pub async fn warm(&self, s: &Settings) {
        if s.enhance_provider != EnhanceProvider::Local {
            return;
        }
        if let Ok(path) = self.local_model_path(&s.enhance_local_model) {
            if let Err(e) = self.llama.ensure(&path).await {
                log::warn!("Vorladen des Enhance-Modells fehlgeschlagen: {e:#}");
            }
        }
    }

    pub async fn complete(
        &self,
        s: &Settings,
        system: &str,
        user: &str,
        max_tokens: u32,
        timeout: Duration,
        allow_truncated: bool,
    ) -> anyhow::Result<String> {
        match s.enhance_provider {
            EnhanceProvider::Local => {
                let path = self.local_model_path(&s.enhance_local_model)?;
                let _in_use = self.llama.in_use();
                let (port, key) = self.llama.ensure(&path).await?;
                let base = format!("http://127.0.0.1:{port}/v1");
                api::chat(api::ChatRequest {
                    base_url: &base,
                    api_key: Some(&key),
                    model: "local",
                    system,
                    user,
                    max_tokens,
                    timeout,
                    disable_thinking: true,
                    allow_truncated,
                })
                .await
            }
            EnhanceProvider::Api => {
                api::chat(api::ChatRequest {
                    base_url: &s.enhance_api_base_url,
                    api_key: Some(&s.enhance_api_key),
                    model: &s.enhance_api_model,
                    system,
                    user,
                    max_tokens,
                    timeout,
                    disable_thinking: false,
                    allow_truncated,
                })
                .await
            }
            EnhanceProvider::Cli => {
                let prompt = format!("{system}\n\n{user}");
                cli::run(&s.enhance_cli_command, &prompt, timeout).await
            }
        }
    }

    pub fn system_prompt(s: &Settings) -> &str {
        if s.enhance_system_prompt.trim().is_empty() {
            DEFAULT_SYSTEM_PROMPT
        } else {
            &s.enhance_system_prompt
        }
    }

    pub async fn enhance_dictation(
        &self,
        s: &Settings,
        transcript: &str,
        ctx: &DictationContext<'_>,
    ) -> anyhow::Result<String> {
        let user = dictation_user_prompt(transcript, ctx);
        let max_tokens = (transcript.chars().count() as u32 / 2 + 256).min(4096);
        let timeout = Duration::from_secs(s.enhance_timeout_sec.max(5) as u64);
        let out = self.complete(s, Self::system_prompt(s), &user, max_tokens, timeout, false).await?;
        sanitize_output(&out, transcript, Some(dictation_limit(transcript))).ok_or_else(unusable)
    }

    pub async fn edit(&self, s: &Settings, instruction: &str, text: Option<&str>) -> anyhow::Result<String> {
        let user = edit_user_prompt(instruction, text);
        // Ohne Markierung schreibt das Modell neu: Aus „Schreib eine Einladung“ darf eine Seite werden.
        let len = text.map(|t| t.chars().count()).unwrap_or(1500) as u32;
        let max_tokens = (len + 512).min(6000);
        let timeout = Duration::from_secs((s.enhance_timeout_sec.max(5) * 2) as u64);
        let out = self.complete(s, EDIT_SYSTEM_PROMPT, &user, max_tokens, timeout, false).await?;
        sanitize_output(&out, text.unwrap_or(instruction), text.map(dictation_limit)).ok_or_else(unusable)
    }

    pub async fn meeting_notes(&self, s: &Settings, transcript: &str) -> anyhow::Result<String> {
        const PART: usize = 30_000;
        let timeout = Duration::from_secs(240);
        if transcript.chars().count() <= PART {
            let (system, user) = meeting_notes_prompts(transcript, &s.ui_language);
            return self.complete(s, &system, &user, 1500, timeout, true).await;
        }
        // Lange Meetings: erst Teile zusammenfassen, dann zusammenführen.
        let chars: Vec<char> = transcript.chars().collect();
        let mut partials = Vec::new();
        for chunk in chars.chunks(PART) {
            let part: String = chunk.iter().collect();
            let (system, user) = meeting_notes_prompts(&part, &s.ui_language);
            partials.push(self.complete(s, &system, &user, 1200, timeout, true).await?);
        }
        let joined = partials.join("\n\n---\n\n");
        let (system, _) = meeting_notes_prompts("", &s.ui_language);
        let user = format!(
            "These are notes for consecutive parts of one meeting. Merge them into one set of notes, removing duplicates:\n<<<\n{joined}\n>>>"
        );
        self.complete(s, &system, &user, 1800, timeout, true).await
    }
}

#[cfg(test)]
mod tests {
    use super::{dictation_limit, sanitize_output};

    fn clean(output: &str, input: &str) -> Option<String> {
        sanitize_output(output, input, Some(dictation_limit(input)))
    }

    #[test]
    fn strips_preface_and_fences() {
        assert_eq!(clean("Hier ist der überarbeitete Text:\nHallo Welt.", "hallo welt").as_deref(), Some("Hallo Welt."));
        assert_eq!(clean("```\nHallo\n```", "hallo").as_deref(), Some("Hallo"));
        assert_eq!(clean("```text\nHallo\n```", "hallo").as_deref(), Some("Hallo"));
        assert_eq!(clean("```Hallo```", "hallo").as_deref(), Some("Hallo"));
        assert_eq!(clean("<<<\nHallo\n>>>", "hallo").as_deref(), Some("Hallo"));
        assert_eq!(clean("As an AI, I cannot", "x"), None);
    }

    #[test]
    fn anfuehrungszeichen_nur_als_verpackung_entfernen() {
        assert_eq!(clean("\"Hallo Welt.\"", "hallo welt").as_deref(), Some("Hallo Welt."));
        assert_eq!(clean("„Hallo Welt.“", "hallo welt").as_deref(), Some("Hallo Welt."));
        for text in ["Sie sagte: „Hallo“", "„Hallo“, sagte sie.", "„Ja“ oder „Nein“", "\"A\" and \"B\""] {
            assert_eq!(clean(text, "sie sagte hallo ja oder nein").as_deref(), Some(text));
        }
    }

    #[test]
    fn diktierter_inhalt_ist_keine_verpackung() {
        assert_eq!(clean("I cannot come tomorrow.", "i cannot come tomorrow").as_deref(), Some("I cannot come tomorrow."));
        let list = "Hier ist die Liste:\n- Milch\n- Brot";
        assert_eq!(clean(list, "hier ist die liste milch brot").as_deref(), Some(list));
        assert_eq!(clean("a >>> b", "a größer b").as_deref(), Some("a >>> b"));
    }

    #[test]
    fn nur_neue_texte_duerfen_viel_laenger_sein() {
        let long = "Wort ".repeat(400);
        assert_eq!(clean(&long, "schreib etwas"), None);
        assert!(sanitize_output(&long, "schreib etwas", None).is_some());
    }
}
