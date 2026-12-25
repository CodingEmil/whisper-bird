//! Enhance über eine lokal installierte CLI (Claude Code, Codex, Gemini CLI,
//! Pi, Copilot CLI oder ein eigener Befehl). Der komplette Prompt geht über stdin hinein.

use crate::i18n::tr;
use std::time::Duration;

pub fn preset_command(preset: &str) -> &'static str {
    match preset {
        "claude" => "claude -p --model haiku",
        "codex" => "codex exec --skip-git-repo-check -",
        "gemini" => "gemini -m gemini-2.5-flash -p \" \"",
        // Pi liest den Prompt aus stdin; ohne Session-Datei und ohne Tools.
        "pi" => "pi -p --no-session --no-tools",
        // Copilot CLI nimmt den Prompt aus stdin, -s gibt nur die Antwort aus.
        "copilot" => "copilot -s --no-ask-user",
        _ => "",
    }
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
