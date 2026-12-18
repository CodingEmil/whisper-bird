//! Eingaben nur an das zuvor ausgewählte Ziel senden. Einen späteren Kopiervorgang
//! des Nutzers beim Wiederherstellen der Zwischenablage nicht überschreiben.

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
    anyhow::ensure!(target.window.is_some(), "Zielfenster nicht erkennbar – Bedienungshilfen prüfen");
    anyhow::ensure!(matches_target(target, &foreground::active_app()), "Zielfenster hat den Fokus verloren");
    Ok(())
}

pub fn insert_text(text: &str, target: &AppContext, opts: &InsertOptions) -> anyhow::Result<()> {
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
            let before = clipboard::sequence();
            let snapshot = (!opts.keep_in_clipboard).then(clipboard::snapshot);
            check_focus(target)?;
            anyhow::ensure!(clipboard::sequence() == before, "Zwischenablage wurde geändert");
            let own = clipboard::set_text(text, !opts.keep_in_clipboard)?;
            std::thread::sleep(Duration::from_millis(25));
            let result = check_focus(target).and_then(|_| {
                anyhow::ensure!(clipboard::sequence() == own, "Zwischenablage wurde geändert");
                input::paste();
                Ok(())
            });
            if let Some(snapshot) = snapshot {
                if result.is_ok() { std::thread::sleep(PASTE_SETTLE); }
                clipboard::restore(&snapshot, own);
            }
            result?;
        }
    }
    if opts.auto_enter {
        std::thread::sleep(Duration::from_millis(if opts.keep_in_clipboard { 120 } else { 30 }));
        check_focus(target)?;
        input::enter();
    }
    Ok(())
}

/// Nur die erste Änderung nach Strg+C auswerten. Ohne Markierung die Zwischenablage nicht leeren.
pub fn capture_selection(target: &AppContext) -> Option<String> {
    input::wait_modifiers_released(Duration::from_millis(1200));
    let before = clipboard::sequence();
    let snapshot = clipboard::snapshot();
    check_focus(target).ok()?;
    if clipboard::sequence() != before { return None; }
    input::copy();
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        std::thread::sleep(Duration::from_millis(15));
        let copied = clipboard::sequence();
        if copied != before {
            std::thread::sleep(Duration::from_millis(40));
            return finish_capture(
                check_focus(target).is_ok(),
                || clipboard::sequence() == copied,
                clipboard::get_text,
                || clipboard::restore(&snapshot, copied),
            );
        }
    }
    None
}

/// Kopierte Markierung übernehmen und die Zwischenablage zurückgeben, auch wenn das Ziel
/// inzwischen den Fokus verloren hat. Hat der Nutzer selbst kopiert, bleibt sein Inhalt.
fn finish_capture(
    focused: bool,
    unchanged: impl Fn() -> bool,
    text: impl FnOnce() -> Option<String>,
    restore: impl FnOnce(),
) -> Option<String> {
    let text = if focused && unchanged() { text() } else { None };
    if !unchanged() { return None; }
    restore();
    text.filter(|t| !t.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_restores_clipboard_after_focus_loss() {
        let run = |focused, unchanged| {
            let restored = std::cell::Cell::new(false);
            let text = finish_capture(focused, || unchanged, || Some("Markierung".into()), || restored.set(true));
            (text, restored.get())
        };
        assert_eq!(run(true, true), (Some("Markierung".into()), true));
        assert_eq!(run(false, true), (None, true));
        // Der Nutzer hat inzwischen selbst kopiert: nichts überschreiben.
        assert_eq!(run(true, false), (None, false));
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
