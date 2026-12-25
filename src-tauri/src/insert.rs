//! Eingaben nur an das zuvor ausgewählte Ziel senden. Einen späteren Kopiervorgang
//! des Nutzers beim Wiederherstellen der Zwischenablage nicht überschreiben.

use crate::i18n::tr;
use crate::platform::{clipboard, foreground::{self, AppContext}, input};
use crate::settings::PasteMethod;
use std::time::{Duration, Instant};

pub struct InsertOptions {
    pub method: PasteMethod,
    pub keep_in_clipboard: bool,
    pub auto_enter: bool,
}

const PASTE_SETTLE: Duration = Duration::from_millis(450);

fn matches_target(target: &AppContext, current: &AppContext) -> bool {
    #[cfg(windows)]
    if target.pid != current.pid { return false; }
    #[cfg(target_os = "macos")]
    if target.window != current.window { return false; }
    target.handle != 0 && target.handle == current.handle && target.exe == current.exe
        && target.bundle_id == current.bundle_id
}

fn check_focus(target: &AppContext) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    anyhow::ensure!(target.window.is_some(), "{}", tr("Zielfenster nicht erkennbar – Bedienungshilfen prüfen", "Target window not recognized – check Accessibility access"));
    anyhow::ensure!(matches_target(target, &foreground::active_app()), "{}", tr("Zielfenster hat den Fokus verloren", "The target window lost focus"));
    Ok(())
}

/// Steuerzeichen entfernen: Sie wirken in vielen Programmen wie Tastendrücke oder beenden
/// im Terminal das geschützte Einfügen. In Terminals bleibt zudem alles in einer Zeile, damit
/// eine (womöglich manipulierte) Modellantwort dort keinen Befehl abschickt.
pub fn clean_text(text: &str, terminal: bool) -> String {
    let text = text.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n");
    let text: String = text.chars().filter(|c| matches!(c, '\n' | '\t') || !c.is_control()).collect();
    if !terminal { return text; }
    let lines: Vec<String> = text.split('\n').map(|l| l.replace('\t', " ")).filter(|l| !l.trim().is_empty()).collect();
    lines.join(" ")
}

pub fn insert_text(text: &str, target: &AppContext, opts: &InsertOptions) -> anyhow::Result<()> {
    let text = clean_text(text, target.is_terminal());
    let text = text.as_str();
    if text.is_empty() { return Ok(()); }
    input::wait_modifiers_released(Duration::from_millis(1200));
    check_focus(target)?;
    match opts.method {
        PasteMethod::Type => {
            // Auch nach den kurzen Pausen zwischen Eingabeblöcken erneut prüfen.
            let mut start = 0;
            for (end, _) in text.char_indices().step_by(16).skip(1) {
                check_focus(target)?;
                input::type_text(&text[start..end]);
                start = end;
            }
            check_focus(target)?;
            input::type_text(&text[start..]);
            if opts.keep_in_clipboard { clipboard::set_text(text, false)?; }
        }
        PasteMethod::Clipboard => {
            paste_via_clipboard(text, opts.keep_in_clipboard, || check_focus(target), input::paste)?;
        }
    }
    // Nie in Terminals: Dort liefe ein (womöglich manipulierter) Text sofort als Befehl.
    if opts.auto_enter && !target.is_terminal() {
        std::thread::sleep(Duration::from_millis(if opts.keep_in_clipboard { 120 } else { 30 }));
        check_focus(target)?;
        input::enter();
    }
    Ok(())
}

/// Legt den Text in die Zwischenablage, fügt ihn ein und gibt den vorherigen Inhalt zurück.
/// Ob dort noch unser Text liegt, entscheidet der Inhalt: Die Sequenznummer erhöht Windows
/// nach dem Schließen auch selbst, wenn es weitere Textformate ergänzt.
fn paste_via_clipboard(
    text: &str,
    keep: bool,
    check_target: impl Fn() -> anyhow::Result<()>,
    paste: impl FnOnce(),
) -> anyhow::Result<()> {
    let snapshot = (!keep).then(clipboard::snapshot);
    clipboard::set_text(text, !keep)?;
    std::thread::sleep(Duration::from_millis(25));
    let result = check_target().and_then(|_| {
        anyhow::ensure!(clipboard::holds(text), "{}", tr("Zwischenablage wurde geändert", "The clipboard was changed"));
        paste();
        Ok(())
    });
    if let Some(snapshot) = snapshot {
        if result.is_ok() { std::thread::sleep(PASTE_SETTLE); }
        let current = clipboard::sequence();
        if clipboard::holds(text) { clipboard::restore(&snapshot, current); }
    }
    result
}

/// Markierung per Strg+C auslesen. Ohne Markierung bleibt die Zwischenablage unberührt.
pub fn capture_selection(target: &AppContext) -> Option<String> {
    input::wait_modifiers_released(Duration::from_millis(1200));
    let snapshot = clipboard::snapshot();
    check_focus(target).ok()?;
    // Erst nach dem Sichern lesen: Schon das Auslesen kann die Nummer erhöhen.
    let before = clipboard::sequence();
    input::copy();
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        std::thread::sleep(Duration::from_millis(15));
        if clipboard::sequence() != before {
            return finish_capture(&snapshot, check_focus(target).is_ok());
        }
    }
    None
}

/// Kopierte Markierung übernehmen und die Zwischenablage zurückgeben, auch wenn das Ziel
/// inzwischen den Fokus verloren hat. Hat der Nutzer selbst kopiert, bleibt sein Inhalt.
fn finish_capture(snapshot: &clipboard::Snapshot, focused: bool) -> Option<String> {
    // Manche Apps setzen mehrere Formate nacheinander.
    let mut copied = clipboard::sequence();
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(40));
        let now = clipboard::sequence();
        if now == copied { break; }
        copied = now;
    }
    let text = clipboard::get_text();
    let current = clipboard::sequence();
    if current != copied && clipboard::get_text() != text { return None; }
    clipboard::restore(snapshot, current);
    text.filter(|t| focused && !t.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mit der echten Zwischenablage. Ein einziger Test, weil alle dieselbe benutzen.
    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn echte_zwischenablage_einfuegen_und_zurueckgeben() {
        let pasted = std::cell::Cell::new(false);
        let paste = || pasted.set(clipboard::holds("Diktat äöü\nZeile 2 "));
        clipboard::set_text("vorher", false).unwrap();
        paste_via_clipboard("Diktat äöü\nZeile 2 ", false, || Ok(()), paste).unwrap();
        assert!(pasted.get(), "beim Einfügen lag nicht der diktierte Text bereit");
        assert!(clipboard::holds("vorher"), "vorheriger Inhalt fehlt");

        // Text soll in der Zwischenablage bleiben.
        paste_via_clipboard("bleibt", true, || Ok(()), || {}).unwrap();
        assert!(clipboard::holds("bleibt"));

        // Ziel verliert den Fokus: nicht einfügen, aber zurückgeben.
        let lost = || anyhow::bail!("Fokus verloren");
        assert!(paste_via_clipboard("Diktat", false, lost, || panic!("eingefügt")).is_err());
        assert!(clipboard::holds("bleibt"));

        // Der Nutzer kopiert währenddessen selbst: nicht überschreiben.
        let own_copy = || clipboard::set_text("eigene Kopie", false).unwrap();
        paste_via_clipboard("Diktat", false, || Ok(()), own_copy).unwrap();
        assert!(clipboard::holds("eigene Kopie"));

        // Markierung auslesen, mit und ohne Fokus.
        for focused in [true, false] {
            let snapshot = clipboard::snapshot();
            clipboard::set_text("Markierung", false).unwrap();
            let text = finish_capture(&snapshot, focused);
            assert_eq!(text.as_deref(), focused.then_some("Markierung"));
            assert!(clipboard::holds("eigene Kopie"));
        }
    }

    #[test]
    fn steuerzeichen_werden_entfernt() {
        assert_eq!(clean_text("Hallo\r\n\tWelt äöü 👋🏽\rEnde\n", false), "Hallo\n\tWelt äöü 👋🏽\nEnde\n");
        assert_eq!(clean_text("a\u{1b}[201~b\u{3}\u{8}\u{7f}\u{9b}c", false), "a[201~bc");
    }

    #[test]
    fn im_terminal_bleibt_alles_in_einer_zeile() {
        assert_eq!(clean_text("echo a\n\r\nrm b\r\tc\u{2028}d\n", true), "echo a rm b  c d");
        assert_eq!(clean_text("git status ", true), "git status ");
        assert_eq!(clean_text("\n", true), "");
        let app = |exe: &str, bundle_id: &str| AppContext { exe: exe.into(), bundle_id: bundle_id.into(), ..Default::default() };
        assert!(app("windowsterminal.exe", "").is_terminal());
        assert!(app("iterm2", "com.googlecode.iterm2").is_terminal());
        assert!(!app("slack.exe", "").is_terminal());
        // Unbekanntes Programm in einem Konsolenfenster.
        assert!(AppContext { console: true, ..app("nu.exe", "") }.is_terminal());
        // Entwicklungsumgebungen: kein Terminal, haben aber eines.
        assert!(!app("cursor.exe", "").is_terminal() && app("cursor.exe", "").may_run_lines());
        assert!(app("intellij idea", "com.jetbrains.intellij").may_run_lines());
        assert!(!app("slack.exe", "").may_run_lines());
        assert!(!app("", "").is_terminal());
    }

    #[test]
    fn focus_change_cancels_input_even_in_same_app() {
        let target = AppContext { handle: 10, exe: "chat".into(), ..Default::default() };
        assert!(matches_target(&target, &target));
        assert!(!matches_target(&target, &AppContext { handle: 11, ..target.clone() }));
        assert!(!matches_target(&target, &AppContext { exe: "other".into(), ..target.clone() }));
        assert!(!matches_target(&AppContext::default(), &AppContext::default()));
    }
}
