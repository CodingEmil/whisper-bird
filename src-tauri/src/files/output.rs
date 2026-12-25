use crate::i18n::tr;
use anyhow::Context;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub(super) fn write(source: &Path, configured: Option<&Path>, text: &str) -> anyhow::Result<PathBuf> {
    // Nur die ausdrückliche Auswahl „Neben der Quelldatei“ erlaubt diesen Ort.
    let dir = match configured {
        Some(dir) => {
            anyhow::ensure!(dir.is_dir(), "{}: {}", tr("Ausgabeordner nicht verfügbar", "Output folder unavailable"), dir.display());
            dir
        }
        None => source.parent().context("Quellordner unbekannt")?,
    };
    let stem = source.file_stem().context("Ungültiger Dateiname")?.to_string_lossy();
    for i in 1u32.. {
        let name = if i == 1 { format!("{stem}.txt") } else { format!("{stem} ({i}).txt") };
        let output = dir.join(name);
        let mut file = match std::fs::File::create_new(&output) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            result => result.with_context(|| format!("{}: {}", tr("Ausgabe nicht möglich", "Could not write"), output.display()))?,
        };
        if let Err(e) = file.write_all(text.as_bytes()).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(&output);
            return Err(e.into());
        }
        return Ok(output);
    }
    anyhow::bail!("Kein freier Dateiname")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_fallback_or_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("private.wav");
        assert!(write(&source, Some(&dir.path().join("missing")), "private").is_err());
        assert!(!source.with_extension("txt").exists());
        let (first, second) = std::thread::scope(|scope| {
            let one = scope.spawn(|| write(&source, None, "one").unwrap());
            let two = scope.spawn(|| write(&source, Some(dir.path()), "two").unwrap());
            (one.join().unwrap(), two.join().unwrap())
        });
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(first).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(second).unwrap(), "two");
    }
}
