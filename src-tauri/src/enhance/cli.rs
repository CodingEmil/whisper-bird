//! Enhance über eine lokal installierte CLI (Claude Code, Codex, Gemini CLI,
//! Pi, Copilot CLI oder ein eigener Befehl). Der komplette Prompt geht über stdin hinein.

use crate::i18n::tr;
use std::time::Duration;

/// Regel für die Gemini CLI, die keinen Schalter zum Abschalten der Werkzeuge hat.
/// Liegt bei jedem Aufruf im Arbeitsverzeichnis, die Vorlage verweist mit `--policy` darauf.
const GEMINI_POLICY: (&str, &str) =
    ("no-tools.toml", "[[rule]]\ntoolName = \"*\"\ndecision = \"deny\"\npriority = 999\n");

/// Vorlagen ohne Werkzeuge: Diktate, Markierungen und Meetings sind fremder Text und
/// könnten Anweisungen enthalten. Dieselben Befehle stehen in `src/pages/Enhance.tsx`.
pub fn preset_command(preset: &str) -> &'static str {
    match preset {
        "claude" => "claude -p --model haiku --tools \"\" --strict-mcp-config",
        // Codex kann nicht alle Werkzeuge abschalten; ohne diese kann es weder Dateien lesen noch ins Netz.
        // --ignore-user-config, weil dort MCP-Server eingetragen sein können.
        "codex" => "codex exec --skip-git-repo-check --ignore-user-config --sandbox read-only --disable shell_tool --disable view_image --disable image_generation --disable apps --disable plugins -c web_search=disabled -",
        "gemini" => "gemini --skip-trust -m gemini-2.5-flash -e none --policy no-tools.toml -p \" \"",
        // Pi liest den Prompt aus stdin; ohne Session-Datei und ohne Tools. --no-tools gilt in
        // aktuellen Versionen (geprüft mit 0.73.1) auch für Werkzeuge aus Erweiterungen.
        "pi" => "pi -p --no-session --no-tools",
        // Copilot CLI nimmt den Prompt aus stdin, -s gibt nur die Antwort aus. Die Verbote gelten
        // auch, falls eine Version den leeren Wert von --available-tools anders versteht.
        "copilot" => "copilot -s --no-ask-user --available-tools=\"\" --disable-builtin-mcps --deny-tool=shell --deny-tool=write --deny-tool=read --deny-tool=url --deny-tool=memory",
        _ => "",
    }
}

/// Unveränderte Vorlagen aus Version 0.2.8 und früher ließen Werkzeuge zu und werden ersetzt.
/// Selbst angepasste Befehle bleiben, wie sie sind.
pub fn upgrade_command(command: &str) -> Option<&'static str> {
    let preset = match command.trim() {
        "claude -p --model haiku" => "claude",
        "codex exec --skip-git-repo-check -" => "codex",
        "gemini -m gemini-2.5-flash -p \" \"" => "gemini",
        "copilot -s --no-ask-user" => "copilot",
        _ => return None,
    };
    Some(preset_command(preset))
}

pub async fn run(command: &str, prompt: &str, timeout: Duration) -> anyhow::Result<String> {
    let command = command.trim();
    if command.is_empty() {
        anyhow::bail!(tr("Kein CLI-Befehl konfiguriert", "No CLI command configured"));
    }
    // Über cmd.exe starten, damit .cmd/.ps1-Shims (npm-Installationen) gefunden werden.
    #[cfg(windows)]
    let mut cmd = {
        let mut cmd = tokio::process::Command::new("cmd.exe");
        cmd.raw_arg(format!("/D /S /C \"{command}\""));
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        cmd
    };
    // macOS: Der PATH der Login-Shell wurde beim Start übernommen (platform::macos::shell).
    #[cfg(not(windows))]
    let mut cmd = {
        let mut cmd = tokio::process::Command::new("/bin/sh");
        cmd.args(["-c", command]);
        cmd
    };
    // Neutrales Arbeitsverzeichnis, damit keine Projektdateien (CLAUDE.md …) greifen.
    let work = tempfile::tempdir()?;
    std::fs::write(work.path().join(GEMINI_POLICY.0), GEMINI_POLICY.1)?;
    cmd.current_dir(work.path());
    let mut response = Vec::new();
    let (status, errors) = crate::process::run(cmd, prompt.as_bytes(), timeout, None, |chunk| {
        anyhow::ensure!(response.len() + chunk.len() <= 8 * 1024 * 1024, "CLI-Antwort zu groß");
        response.extend_from_slice(chunk);
        Ok(())
    }).await?;
    let stdout = String::from_utf8_lossy(&response).trim().to_string();
    if !status.success() {
        let stderr = String::from_utf8_lossy(&errors);
        let detail = stderr.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        if stderr.contains("is not recognized")
            || stderr.contains("wird nicht als interner")
            || stderr.contains("command not found")
            || status.code() == Some(127)
        {
            anyhow::bail!(tr(
                "Befehl nicht gefunden. Ist die CLI installiert und im PATH?",
                "Command not found. Is the CLI installed and on the PATH?"
            ));
        }
        anyhow::bail!("{} ({status}): {detail}", tr("CLI-Fehler", "CLI error"));
    }
    if stdout.is_empty() {
        anyhow::bail!(tr("CLI hat keine Ausgabe geliefert", "The CLI returned no output"));
    }
    Ok(stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorlagen_stimmen_mit_der_oberflaeche_ueberein() {
        let page = include_str!("../../../src/pages/Enhance.tsx");
        for preset in ["claude", "codex", "gemini", "pi", "copilot"] {
            let command = preset_command(preset);
            assert!(page.contains(&format!("{preset}: '{command}',")), "{preset} weicht ab");
        }
    }

    #[test]
    fn nur_unveraenderte_alte_vorlagen_werden_ersetzt() {
        assert_eq!(upgrade_command("claude -p --model haiku"), Some(preset_command("claude")));
        assert_eq!(upgrade_command("gemini -m gemini-2.5-flash -p \" \""), Some(preset_command("gemini")));
        assert_eq!(upgrade_command("claude -p --model sonnet"), None);
        assert_eq!(upgrade_command(preset_command("claude")), None);
    }

    #[tokio::test]
    async fn gemini_regel_liegt_im_arbeitsverzeichnis() {
        let command = if cfg!(windows) { "type no-tools.toml" } else { "cat no-tools.toml" };
        let out = run(command, "", Duration::from_secs(20)).await.unwrap();
        assert!(out.contains("decision = \"deny\""));
    }
}
