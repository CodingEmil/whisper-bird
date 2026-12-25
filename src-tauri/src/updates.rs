//! Sucht auf GitHub nach einer neueren Version, lädt sie im Hintergrund vorab und
//! installiert sie auf Knopfdruck: über den Installer oder, bei der portablen Version,
//! durch Austausch der eigenen Dateien.

use crate::downloads::{self, DownloadProgress, DownloadRequest};
use crate::state::state;
use anyhow::Context;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Seek;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;
use tauri::Emitter;

const RELEASES_API: &str = "https://api.github.com/repos/CodingEmil/whisper-bird/releases?per_page=30";
pub const RELEASES_PAGE: &str = "https://github.com/CodingEmil/whisper-bird/releases";
pub const DOWNLOAD_ID: &str = "app-update";
const UPDATE_KEY: &str = include_str!("../update-public-key.hex");
/// Die App läuft meist tagelang im Tray; deshalb wird nicht nur beim Start gesucht.
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Neue Exe der portablen Version, die beim Beenden gestartet wird.
static REPLACEMENT: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Clone, Debug, Default, Serialize)]
pub struct UpdateStatus {
    pub current: String,
    /// Neuere Version, falls es eine gibt.
    pub latest: Option<String>,
    /// Release-Seite der neueren Version.
    pub url: Option<String>,
    /// Die App kann sich selbst aktualisieren (Installer bzw. portable Zip im Release).
    pub installable: bool,
    /// Das Update ist heruntergeladen und geprüft.
    pub ready: bool,
    /// „Installieren“ wurde gedrückt; es geht los, sobald der Download fertig ist.
    pub installing: bool,
    pub checking: bool,
    /// Letzte erfolgreiche Suche (ms seit 1970).
    pub checked_at: Option<i64>,
    pub error: Option<String>,
    /// Seit dem letzten Start kam ein Update; die Oberfläche meldet es einmal.
    pub just_updated: bool,
    /// Neuerungen der laufenden Version aus ihrem Release-Text.
    pub notes: Vec<String>,
}

/// Wie sich diese Kopie aktualisiert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Installiert: über den Installer des Releases.
    Installer,
    /// Portable Zip: Die App ersetzt ihre eigenen Dateien.
    Portable,
}

/// Nur nach erfolgreicher Prüfung der Release-Signatur erzeugen.
#[derive(Clone, PartialEq, Eq)]
struct Package {
    url: String,
    name: String,
    size: u64,
    sha256: String,
}

pub struct Updates {
    current: Version,
    /// Keiner im Entwicklungsbuild: Der aktualisiert sich nie selbst.
    mode: Option<Mode>,
    status: Mutex<UpdateStatus>,
    package: Mutex<Option<Package>>,
}

impl Updates {
    pub fn new(current: Version) -> Self {
        let status = UpdateStatus {
            current: current.to_string(),
            ..Default::default()
        };
        Self {
            current,
            mode: detect_mode(),
            status: Mutex::new(status),
            package: Mutex::new(None),
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.status.lock().unwrap().clone()
    }

    fn update(&self, f: impl FnOnce(&mut UpdateStatus)) {
        f(&mut self.status.lock().unwrap());
        self.changed();
    }

    fn changed(&self) {
        let _ = state().app.emit("update-status", self.status());
    }
}

fn detect_mode() -> Option<Mode> {
    // macOS: Selbst-Update kommt später (signiertes .app-Bundle tauschen).
    // Bis dahin zeigt die App nur die neue Version mit Link zur Release-Seite.
    if cfg!(debug_assertions) || cfg!(target_os = "macos") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    // Der Installer legt seine uninstall.exe neben die App.
    Some(if exe.parent()?.join("uninstall.exe").exists() {
        Mode::Installer
    } else {
        Mode::Portable
    })
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
    body: Option<String>,
}

impl Release {
    fn version(&self) -> Option<Version> {
        Version::parse(self.tag_name.trim_start_matches('v')).ok()
    }
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// „sha256:…“, von GitHub berechnet.
    digest: Option<String>,
}

/// Mac-Versionen erscheinen seltener: Dort zählen nur Releases, denen eine .dmg beiliegt.
fn for_platform(mut releases: Vec<Release>, mac: bool) -> Vec<Release> {
    releases.retain(|r| !mac || r.assets.iter().any(|a| a.name.ends_with(".dmg")));
    releases
}

/// Neueste Version über `current`. Vorabversionen zählen nur, wenn schon eine läuft.
fn newer(releases: Vec<Release>, current: &Version) -> Option<(Version, Release)> {
    let beta = !current.pre.is_empty();
    releases
        .into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| Some((r.version()?, r)))
        .filter(|(v, r)| beta || (v.pre.is_empty() && !r.prerelease))
        .filter(|(v, _)| v > current)
        .max_by(|a, b| a.0.cmp(&b.0))
}

/// Der Link kommt aus der Antwort von GitHub und wird im Browser geöffnet: nur eigene Releases.
fn is_release_page(url: &str) -> bool {
    url.strip_prefix(RELEASES_PAGE).is_some_and(|rest| rest.starts_with("/tag/"))
}

/// Die Stichpunkte über der ersten `---`-Linie; darunter steht der Installationshinweis.
fn release_notes(body: &str) -> Vec<String> {
    body.lines()
        .map(str::trim)
        .take_while(|l| *l != "---")
        .filter_map(|l| l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")))
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Gegenstück zu scripts/sign-updates.mjs. Ein GitHub-Digest allein beweist
/// nicht, dass der Herausgeber diese Version für diese Plattform freigegeben hat.
fn pick_package(release: &Release, mode: Mode, public_key: &str) -> Option<Package> {
    let version = release.version()?;
    let tag = format!("v{version}");
    if release.tag_name != tag {
        return None;
    }
    let name = match mode {
        Mode::Installer => format!("Whisper.Bird_{version}_x64-setup.exe"),
        Mode::Portable => format!("Whisper-Bird_{version}_x64-portable.zip"),
    };
    let a = release.assets.iter().find(|a| a.name == name)?;
    let url = format!("{RELEASES_PAGE}/download/{tag}/{name}");
    let hash = a.digest.as_deref()?.strip_prefix("sha256:")?;
    if a.browser_download_url != url || a.size == 0 || hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let message = format!("whisper-bird/windows-x64/v1\n{tag}\n{name}\n{}\n{hash}", a.size);
    let key = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, hex::decode(public_key.trim()).ok()?);
    let signed = release.body.as_deref()?.lines().filter_map(|line| {
        let signature = line.trim().strip_prefix("<!-- whisper-bird-ed25519-v1:")?.strip_suffix(" -->")?;
        if signature.len() != 128 { return None; }
        hex::decode(signature).ok()
    }).any(|sig| key.verify(message.as_bytes(), &sig).is_ok());
    signed.then(|| Package { url, name, size: a.size, sha256: hash.to_owned() })
}

fn dir() -> PathBuf {
    state().dirs.data.join("updates")
}

/// Liste der Dateien, die ein portables Update als *.old zurückgelassen hat.
fn leftovers_file() -> PathBuf {
    state().dirs.data.join("update-leftovers.txt")
}

/// Löscht im Update-Ordner alles außer dem Paket, das noch gebraucht wird.
fn prune(keep: Option<&str>) {
    let Ok(entries) = std::fs::read_dir(dir()) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if keep.is_some_and(|k| name == k || name == format!("{k}.part")) {
            continue;
        }
        let _ = std::fs::remove_file(entry.path());
    }
}

/// Bis zum Start des Installers weder Schreiben noch Austausch unter Windows erlauben.
fn verified_file(path: &Path, pkg: &Package) -> anyhow::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ
    }
    let mut file = options.open(path)?;
    anyhow::ensure!(file.metadata()?.len() == pkg.size, "Falsche Update-Größe");
    anyhow::ensure!(downloads::sha256_reader(&mut file)? == pkg.sha256, "Update-Prüfsumme ungültig");
    file.rewind()?;
    Ok(file)
}

async fn fetch(current: &Version) -> anyhow::Result<Vec<Release>> {
    let client = reqwest::Client::builder()
        .user_agent(format!("WhisperBird/{current}"))
        .timeout(Duration::from_secs(20))
        .build()?;
    let releases: Vec<Release> = client
        .get(RELEASES_API)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(releases)
}

/// Fragt GitHub nach der neuesten Version und lädt sie gleich vorab; läuft schon eine
/// Suche, passiert nichts.
pub async fn check() {
    let up = &state().updates;
    {
        let mut s = up.status.lock().unwrap();
        if s.checking || s.installing || state().downloads.is_active(DOWNLOAD_ID) {
            return;
        }
        s.checking = true;
    }
    up.changed();
    let result = fetch(&up.current).await;
    let found = {
        let mut s = up.status.lock().unwrap();
        s.checking = false;
        match result {
            Ok(releases) => {
                s.notes = releases
                    .iter()
                    .find(|r| r.version().as_ref() == Some(&up.current))
                    .and_then(|r| r.body.as_deref())
                    .map(release_notes)
                    .unwrap_or_default();
                let found = newer(for_platform(releases, cfg!(target_os = "macos")), &up.current);
                if let Some((v, _)) = &found {
                    log::info!("Update verfügbar: {v}");
                }
                let package = found.as_ref().zip(up.mode).and_then(|((_, r), mode)| pick_package(r, mode, UPDATE_KEY));
                let rejected = found.is_some() && up.mode.is_some() && package.is_none();
                let mut current = up.package.lock().unwrap();
                // Ein noch neueres Release ersetzt ein schon geladenes.
                if *current != package {
                    s.ready = false;
                }
                *current = package.clone();
                s.installable = package.is_some();
                s.latest = found.as_ref().filter(|_| !rejected).map(|(v, _)| v.to_string());
                s.url = found.filter(|_| !rejected).map(|(_, r)| r.html_url).filter(|url| is_release_page(url));
                s.checked_at = Some(chrono::Utc::now().timestamp_millis());
                s.error = rejected.then(|| "Kein gültig signiertes Update-Paket gefunden".to_string());
                Some(package)
            }
            Err(e) => {
                log::warn!("Update-Suche fehlgeschlagen: {e:#}");
                s.error = Some(format!("{e:#}"));
                None
            }
        }
    };
    up.changed();
    crate::tray::rebuild();
    if let Some(package) = found {
        prune(package.as_ref().map(|p| p.name.as_str()));
        if let Some(pkg) = package {
            prefetch(pkg);
        }
    }
}

/// Beim Start: erkennt ein gerade eingespieltes Update, räumt auf und sucht dann
/// täglich nach neuen Versionen, solange das nicht abgeschaltet ist.
pub fn init() {
    detect_update();
    remove_leftovers();
    if !state().settings().check_updates {
        let _ = std::fs::remove_dir_all(dir());
    }
    tauri::async_runtime::spawn(async {
        loop {
            if state().settings().check_updates {
                check().await;
            }
            tokio::time::sleep(INTERVAL).await;
        }
    });
}

/// Läuft eine neuere Version als beim letzten Mal, meldet die Oberfläche das, bis es
/// quittiert ist. Egal, ob über die App, den Installer oder von Hand aktualisiert wurde.
fn detect_update() {
    // Der Entwicklungsbuild teilt sich die Einstellungen mit der installierten App; seine
    // Versionsnummer (0.1.0 gilt als neuer als jede Beta) würde deren Hinweis verschlucken.
    if cfg!(debug_assertions) {
        return;
    }
    let st = state();
    let s = st.settings();
    let up = &st.updates;
    if s.last_version == up.status().current {
        return;
    }
    let updated = match Version::parse(&s.last_version) {
        Ok(last) => last < up.current,
        // Noch nichts gemerkt: eine Neuinstallation – oder ein Update von einer Version,
        // die sich das noch nicht gemerkt hat; dann ist die Einrichtung schon erledigt.
        Err(_) => s.onboarding_done,
    };
    if updated {
        up.status.lock().unwrap().just_updated = true;
    } else {
        notice_seen();
    }
}

/// Der Hinweis auf das Update ist gelesen.
pub fn notice_seen() {
    let st = state();
    let current = st.updates.status().current;
    st.updates.update(|s| s.just_updated = false);
    st.update_settings(|s| s.last_version = current);
}

/// Lädt das Paket im Hintergrund, damit „Installieren“ sofort loslegen kann.
fn prefetch(pkg: Package) {
    let st = state();
    if st.updates.status().ready || st.downloads.is_active(DOWNLOAD_ID) {
        return;
    }
    let dest = dir().join(&pkg.name);
    if verified_file(&dest, &pkg).is_ok() {
        finished(&st.app, true);
        return;
    }
    let req = DownloadRequest {
        id: DOWNLOAD_ID.into(),
        url: pkg.url,
        dest,
        size: pkg.size,
        sha256: Some(pkg.sha256),
    };
    st.downloads.start_with(st.app.clone(), req, finished);
}

fn finished(_app: &tauri::AppHandle, ok: bool) {
    let up = &state().updates;
    let install = {
        let mut s = up.status.lock().unwrap();
        if ok {
            s.ready = true;
        } else {
            s.installing = false;
        }
        ok && s.installing
    };
    up.changed();
    if install {
        apply();
    }
}

/// „Installieren“: sofort, wenn das Update schon geladen ist, sonst nach dem Download.
pub fn install() -> anyhow::Result<()> {
    let st = state();
    if st.dictation.is_busy() || st.meeting.is_active() {
        anyhow::bail!(crate::i18n::t(&st.settings().ui_language, "update_busy"));
    }
    let (pkg, ready) = {
        let mut s = st.updates.status.lock().unwrap();
        if s.installing { return Ok(()); }
        anyhow::ensure!(!s.checking, "Update-Suche läuft noch");
        let pkg = st.updates.package.lock().unwrap().clone().context("Kein installierbares Update gefunden")?;
        s.installing = true;
        (pkg, s.ready)
    };
    st.updates.changed();
    if ready {
        apply();
    } else {
        prefetch(pkg);
    }
    Ok(())
}

/// Startet den Installer bzw. tauscht die Dateien aus und beendet die App.
fn apply() {
    std::thread::spawn(|| {
        let st = state();
        let result = if st.dictation.is_busy() || st.meeting.is_active() {
            Err(anyhow::anyhow!(crate::i18n::t(&st.settings().ui_language, "update_busy")))
        } else {
            launch()
        };
        match result {
            Ok(()) => {
                log::info!("Update wird installiert, Whisper Bird beendet sich");
                st.enhancer.llama.stop();
                st.app.exit(0);
            }
            Err(e) => {
                log::error!("Update fehlgeschlagen: {e:#}");
                st.updates.update(|s| {
                    s.installing = false;
                    s.ready = false;
                });
                // Die Oberfläche zeigt den Fehler wie einen gescheiterten Download.
                let _ = st.app.emit(
                    "download-progress",
                    DownloadProgress {
                        id: DOWNLOAD_ID.into(),
                        downloaded: 0,
                        total: 0,
                        state: "error",
                        error: Some(format!("{e:#}")),
                    },
                );
            }
        }
    });
}

fn launch() -> anyhow::Result<()> {
    let up = &state().updates;
    let pkg = up.package.lock().unwrap().clone().context("Kein Update geladen")?;
    let path = dir().join(&pkg.name);
    // Auch vorab geladene Pakete unmittelbar vor der Verwendung erneut prüfen.
    let file = verified_file(&path, &pkg)?;
    match up.mode {
        Some(Mode::Installer) => {
            // /P: nur der Fortschritt, keine Seiten (der Autostart bleibt, wie er ist);
            // /UPDATE: über die bestehende Installation; /R: danach neu starten.
            Command::new(&path)
                .args(["/P", "/UPDATE", "/R"])
                .spawn()
                .context("Installer konnte nicht starten")?;
        }
        Some(Mode::Portable) => {
            let exe = std::env::current_exe()?;
            let old = replace_files(file, &exe).context("Update konnte nicht entpackt werden")?;
            let list: Vec<String> = old.iter().map(|p| p.display().to_string()).collect();
            let _ = std::fs::write(leftovers_file(), list.join("\n"));
            *REPLACEMENT.lock().unwrap() = Some(exe);
        }
        None => anyhow::bail!("Der Entwicklungsbuild aktualisiert sich nicht selbst"),
    }
    Ok(())
}

const STAGING_PREFIX: &str = ".whisper-bird-update-";

/// Ersetzt die Dateien neben `exe` durch die aus dem Zip; die Exe darf umbenannt worden sein.
/// Windows erlaubt, eine laufende Exe umzubenennen: Die alten Dateien bleiben als *.old
/// liegen (Rückgabe), bis die neue Version startet und sie löscht.
fn replace_files(file: File, exe: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let dir = exe.parent().context("Programmordner unbekannt")?;
    let mut archive = zip::ZipArchive::new(file)?;

    // Gleiches Dateisystem für rename, keine fremden .new/.old-Dateien anfassen.
    let work = tempfile::Builder::new().prefix(STAGING_PREFIX).tempdir_in(dir)?;
    let mut staged = Vec::new();
    stage(&mut archive, exe, dir, work.path(), &mut staged)?;
    anyhow::ensure!(staged.iter().any(|(target, _)| target == exe), "Die Exe fehlt im Update");
    let mut changed: Vec<(&Path, Option<PathBuf>)> = Vec::new();
    let install = (|| -> anyhow::Result<()> {
        for (i, (target, new)) in staged.iter().enumerate() {
            let backup = if target.try_exists()? {
                anyhow::ensure!(target.symlink_metadata()?.is_file(), "Ungültiges Update-Ziel: {}", target.display());
                let old = work.path().join(format!("{i}.old"));
                std::fs::rename(target, &old)?;
                Some(old)
            } else { None };
            changed.push((target, backup));
            std::fs::rename(new, target)?;
        }
        Ok(())
    })();
    if let Err(error) = install {
        let mut failed = false;
        for (target, backup) in changed.into_iter().rev() {
            if let Err(e) = std::fs::remove_file(target) {
                if e.kind() != std::io::ErrorKind::NotFound { failed = true; }
            }
            if let Some(old) = backup {
                failed |= std::fs::rename(old, target).is_err();
            }
        }
        if failed {
            anyhow::bail!("{error}; Wiederherstellung unvollständig, Sicherungen: {}", work.keep().display());
        }
        return Err(error);
    }
    let old: Vec<_> = changed.into_iter().filter_map(|(_, backup)| backup).collect();
    if !old.is_empty() { let _ = work.keep(); }
    Ok(old)
}

fn stage(
    archive: &mut zip::ZipArchive<std::fs::File>,
    exe: &Path,
    dir: &Path,
    work: &Path,
    staged: &mut Vec<(PathBuf, PathBuf)>,
) -> anyhow::Result<()> {
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else { continue };
        let Some(name) = rel.file_name() else { continue };
        let is_exe = Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        let target = if is_exe { exe.to_path_buf() } else { dir.join(name) };
        anyhow::ensure!(!staged.iter().any(|(p, _)| p.as_os_str().eq_ignore_ascii_case(target.as_os_str())), "Doppeltes Update-Ziel");
        let new = work.join(format!("{i}.new"));
        let mut out = File::create_new(&new)?;
        staged.push((target, new));
        std::io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}

/// Löscht die *.old-Dateien des letzten portablen Updates.
fn remove_leftovers() {
    let file = leftovers_file();
    let Ok(list) = std::fs::read_to_string(&file) else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    for path in list.lines().map(Path::new) {
        let Some(work) = path.parent() else { continue };
        if work.parent() != exe.parent()
            || !work.file_name().is_some_and(|s| s.to_string_lossy().starts_with(STAGING_PREFIX))
            || !work.symlink_metadata().is_ok_and(|m| m.is_dir())
            || path.extension().is_none_or(|ext| ext != "old")
        { continue; }
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_dir(work);
    }
    let _ = std::fs::remove_file(file);
}

/// Startet nach einem portablen Update die neue Version. Läuft ganz am Ende des Beendens:
/// Erst dann hat das Single-Instance-Plugin seine Sperre freigegeben, die die neue
/// Version sonst sofort wieder schließen würde.
pub fn start_replacement() {
    if let Some(exe) = REPLACEMENT.lock().unwrap().take() {
        if let Err(e) = Command::new(&exe).spawn() {
            log::error!("Neue Version konnte nicht starten: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn release(tag: &str, prerelease: bool) -> Release {
        Release {
            tag_name: tag.into(),
            html_url: format!("https://example.com/{tag}"),
            draft: false,
            prerelease,
            assets: Vec::new(),
            body: None,
        }
    }

    #[test]
    fn neuerungen_stehen_ueber_der_linie() {
        let body = "## Neu\n\n- Update-Anzeige in der Seitenleiste\n* Hinweis nach dem Update\n-  \n\n---\n\nInstaller oder portable Zip.\n- kein Stichpunkt";
        assert_eq!(release_notes(body), ["Update-Anzeige in der Seitenleiste", "Hinweis nach dem Update"]);
        // So sehen die bisherigen Releases aus: keine Neuerungen.
        let alt = "Installer (`*-setup.exe`) oder portable Zip.\n\n**Full Changelog**: https://github.com/x/y/compare/a...b";
        assert!(release_notes(alt).is_empty());
    }

    fn pick(releases: Vec<Release>, current: &str) -> Option<String> {
        newer(releases, &Version::parse(current).unwrap()).map(|(v, _)| v.to_string())
    }

    #[test]
    fn neueste_version_gewinnt() {
        let all = || vec![release("v0.1.0-beta.4", true), release("v0.1.0-beta.10", true), release("v0.1.0-beta.9", true)];
        assert_eq!(pick(all(), "0.1.0-beta.4").as_deref(), Some("0.1.0-beta.10"));
        assert_eq!(pick(all(), "0.1.0-beta.10"), None);
    }

    #[test]
    fn vorabversionen_nur_fuer_beta_nutzer() {
        let all = || vec![release("v0.2.0", false), release("v0.3.0-beta.1", true)];
        assert_eq!(pick(all(), "0.1.0").as_deref(), Some("0.2.0"));
        assert_eq!(pick(all(), "0.2.0"), None);
        assert_eq!(pick(all(), "0.1.0-beta.4").as_deref(), Some("0.3.0-beta.1"));
        // Die stabile Version folgt auf ihre Betas.
        assert_eq!(pick(vec![release("v0.1.0", false)], "0.1.0-beta.4").as_deref(), Some("0.1.0"));
    }

    #[test]
    fn mac_ueberspringt_releases_ohne_dmg() {
        let all = || {
            let mut mac = release("v0.3.0", false);
            mac.assets = vec![Asset {
                name: "Whisper.Bird_0.3.0_aarch64.dmg".into(), browser_download_url: String::new(), size: 1, digest: None,
            }];
            vec![release("v0.3.1", false), mac]
        };
        assert_eq!(pick(for_platform(all(), true), "0.2.8").as_deref(), Some("0.3.0"));
        assert_eq!(pick(for_platform(all(), true), "0.3.0"), None);
        assert_eq!(pick(for_platform(all(), false), "0.2.8").as_deref(), Some("0.3.1"));
    }

    #[test]
    fn nur_eigene_release_seiten_werden_geoeffnet() {
        assert!(is_release_page("https://github.com/CodingEmil/whisper-bird/releases/tag/v0.3.0"));
        for url in ["https://github.com/CodingEmil/whisper-bird/releases.evil.test/tag/v1", "file:///C:/x.exe", "https://example.com/v1"] {
            assert!(!is_release_page(url), "{url}");
        }
    }

    #[test]
    fn entwuerfe_und_fremde_tags_zaehlen_nicht() {
        let mut draft = release("v0.5.0", false);
        draft.draft = true;
        assert_eq!(pick(vec![draft, release("nightly", false)], "0.1.0"), None);
    }

    #[test]
    fn nur_signierte_pakete_der_richtigen_version_und_art() {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let signer = Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
        let key = hex::encode(signer.public_key().as_ref());
        let mut r = release("v0.2.7", false);
        let dir = temp_dir("signature");
        let path = dir.join("package");
        std::fs::write(&path, b"abc").unwrap();
        let hash = downloads::sha256_file(&path).unwrap();
        for (mode, name) in [(Mode::Installer, "Whisper.Bird_0.2.7_x64-setup.exe"), (Mode::Portable, "Whisper-Bird_0.2.7_x64-portable.zip")] {
            r.assets = vec![Asset {
                name: name.into(), browser_download_url: format!("{RELEASES_PAGE}/download/v0.2.7/{name}"),
                size: 3, digest: Some(format!("sha256:{hash}")),
            }];
            assert!(pick_package(&r, mode, &key).is_none());
            let msg = format!("whisper-bird/windows-x64/v1\nv0.2.7\n{name}\n3\n{hash}");
            let sig = hex::encode(signer.sign(msg.as_bytes()).as_ref());
            r.body = Some(format!("## Neu\n---\n<!-- whisper-bird-ed25519-v1:{sig} -->"));
            let pkg = pick_package(&r, mode, &key).unwrap();
            assert!(pick_package(&r, mode, UPDATE_KEY).is_none());
            verified_file(&path, &pkg).unwrap();
            std::fs::write(&path, b"xyz").unwrap();
            assert!(verified_file(&path, &pkg).is_err());
            std::fs::write(&path, b"abc").unwrap();
            r.tag_name = "v0.2.8".into();
            assert!(pick_package(&r, mode, &key).is_none());
            r.tag_name = "v0.2.7".into();
            r.assets[0].size = 4;
            assert!(pick_package(&r, mode, &key).is_none());
            r.assets[0].size = 3;
            r.assets[0].digest = None;
            assert!(pick_package(&r, mode, &key).is_none());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("whisper-bird-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        dir
    }

    fn write_zip(path: &Path, files: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn portable_dateien_werden_ersetzt() {
        let dir = temp_dir("portable");
        let app = dir.join("app");
        let exe = app.join("Mein Bird.exe");
        std::fs::write(&exe, "alt").unwrap();
        std::fs::write(app.join("runtime.dll"), "alt").unwrap();
        let zip = dir.join("update.zip");
        write_zip(&zip, &[("Whisper Bird.exe", "neu"), ("runtime.dll", "neu"), ("NOTICES.txt", "neu")]);

        let old = replace_files(File::open(&zip).unwrap(), &exe).unwrap();
        assert_eq!(read(exe.clone()), "neu");
        assert_eq!(read(app.join("runtime.dll")), "neu");
        assert_eq!(read(app.join("NOTICES.txt")), "neu");
        assert_eq!(read(old[0].clone()), "alt");
        assert_eq!(old.len(), 2);
        assert!(!app.join("Whisper Bird.exe").exists());
        assert!(!app.join("runtime.dll.new").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rollback_entfernt_neue_dateien_und_schuetzt_fremde_backups() {
        let dir = temp_dir("rollback");
        let app = dir.join("app");
        let exe = app.join("Whisper Bird.exe");
        std::fs::write(&exe, "original").unwrap();
        std::fs::write(app.join("Whisper Bird.exe.old"), "privat").unwrap();
        std::fs::write(app.join("extra.dll.new"), "privat").unwrap();
        std::fs::create_dir(app.join("blocked.dll")).unwrap();
        let zip = dir.join("update.zip");
        write_zip(&zip, &[("extra.dll", "neu"), ("Bird.exe", "neu"), ("blocked.dll", "neu")]);
        assert!(replace_files(File::open(zip).unwrap(), &exe).is_err());
        assert!(!app.join("extra.dll").exists());
        assert_eq!(read(exe), "original");
        assert_eq!(read(app.join("Whisper Bird.exe.old")), "privat");
        assert_eq!(read(app.join("extra.dll.new")), "privat");
        assert!(app.join("blocked.dll").is_dir());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ohne_exe_bleibt_alles_beim_alten() {
        let dir = temp_dir("kaputt");
        let app = dir.join("app");
        let exe = app.join("Whisper Bird.exe");
        std::fs::write(&exe, "alt").unwrap();
        let zip = dir.join("update.zip");
        write_zip(&zip, &[("runtime.dll", "neu")]);

        assert!(replace_files(File::open(&zip).unwrap(), &exe).is_err());
        assert_eq!(read(exe), "alt");
        assert_eq!(std::fs::read_dir(&app).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
