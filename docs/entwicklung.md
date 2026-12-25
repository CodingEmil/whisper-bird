# Entwickeln

Alles, was du zum Bauen, Testen und Veröffentlichen von Whisper Bird brauchst. Zurück zur
[README](../README.md).

- [Einrichten](#einrichten)
- [Befehle](#befehle)
- [Testen](#testen)
- [Builds und Releases](#builds-und-releases)
- [Aufbau](#aufbau)

## Einrichten

**Windows**, Voraussetzungen (einmalig, z. B. per `winget`): Rust, Bun, CMake, LLVM, Vulkan SDK
und Visual Studio Build Tools mit C++.

```powershell
. .\scripts\env.ps1     # PATH, VULKAN_SDK und LIBCLANG_PATH laden
bun install
bun run tauri dev       # Entwicklungsmodus
bun run tauri build     # Installer (NSIS) unter src-tauri\target\release\bundle
```

**macOS**, Voraussetzungen: Xcode Command Line Tools (`xcode-select --install`), Rust, Bun und
CMake (z. B. `brew install cmake`).

```sh
bun install
bun run tauri dev       # Entwicklungsmodus
bun run tauri build     # Whisper Bird.app und .dmg unter src-tauri/target/release/bundle
```

> [!TIP]
> Der erste Build dauert rund 10 Minuten, weil transcribe.cpp mitgebaut wird (unter Windows
> samt Vulkan-Shadern).

> [!NOTE]
> Im Entwicklungsmodus fragt macOS die Bedienungshilfen für das Terminal bzw. die
> Entwicklungs-Binary ab, nicht für die gebaute App. Nach einem neuen Build kann die Freigabe
> erneut nötig sein.

## Befehle

| Befehl | Wofür |
|---|---|
| `bun run dev` | Nur die Oberfläche im Browser (ohne Backend bleibt sie leer) |
| `bun run test` | UI-Tests |
| `bun run icons` | Icons neu erzeugen |
| `bun run notices` | Lizenzen Dritter neu erzeugen, nach neuen Abhängigkeiten oder Modellen. Einmalig nötig: `cargo install cargo-about --locked --features cli` |
| `bun run shots` | Bildschirmfotos der README neu machen, aus der echten Oberfläche mit Beispieldaten |
| `python scripts/readme-art.py` | Hero-Grafik der README neu zeichnen |

Das Designsystem der Oberfläche steht in [`design.md`](../design.md), die Tokens in
[`src/tokens.css`](../src/tokens.css).

Neue UI-Tests bauen am einfachsten auf [`tests/support/backend.ts`](../tests/support/backend.ts)
auf: Es ersetzt das Backend im Browser durch Beispieldaten, `openApp(page, {}, "Verlauf")` öffnet
die App direkt auf einer Seite.

## Testen

Nach jedem Patch einmal alles durchlaufen lassen:

```powershell
.\scripts\test.ps1            # alles außer Hardware   (bun run test:all)
.\scripts\test.ps1 -Quick     # ohne Modelle, ~1 Minute (bun run test:quick)
.\scripts\test.ps1 -Hardware  # zusätzlich Mikrofon und System-Audio
```

Auf dem Mac dasselbe mit `scripts/test.sh` (`--quick`, `--hardware`).

| Schritt | Was geprüft wird |
|---|---|
| TypeScript | `tsc --noEmit` |
| Rust-Unit-Tests | `cargo test --lib`: Textbereinigung, Sprecher-Glättung, Mischen, Updates, Einstellungen … |
| UI-Tests | Playwright mit gemockter nativer Schnittstelle (einmalig `bun x playwright install chromium`) |
| End-to-End | Echte Modelle und echtes Audio, siehe unten |
| Hardware | Mikrofon nimmt 2 s auf; bei System-Audio wird die Kennedy-Rede abgespielt, mitgeschnitten und erkannt |

### End-to-End-Tests mit echtem Audio

Die Tests in `src-tauri/src/e2e/` arbeiten mit echtem Audio:

- **Diktat:** Die Kennedy-Rede (Beispiel aus whisper.cpp) wird wortgenau erkannt (Wortfehlerrate ≤ 10 %).
- **Datei:** Ein deutscher Wikipedia-Artikel (Ogg, 2:34 min) wird in Abschnitten transkribiert, mit Fortschritt und automatischer Spracherkennung.
- **VAD:** Pausen bleiben frei, Rauschen gilt nicht als Sprache.
- **Meeting mit vier Personen:** 5 Minuten aus dem AMI-Meeting ES2004a laufen ein wie vom Mikrofon (Live-Transkript), danach folgen Sprechererkennung und Neutranskription wie in der App. Verglichen wird mit der AMI-Referenz, wer wann spricht: 4 Sprecher, Zuordnung und DER.
- **Deutscher Dialog:** Zwei Sprecher aus der Gesprochenen Wikipedia im Wechsel, mit exakt bekannten Sprecherwechseln. Geprüft wird auch, ob die Texte beim richtigen Sprecher landen.
- **Getrennte Spuren:** Derselbe Dialog, aber ein Sprecher am Mikrofon und einer im PC-Audio, das zusätzlich als Echo ins Mikrofon zurückläuft. Erwartet: „Ich“ und ein Sprecher der Gegenseite, ohne Echo-Text bei „Ich“.
- **Echtes Geräte-Echo:** Vier echte Aufnahmen aus der Microsoft AEC Challenge (PC-Audio und was das Gerätemikrofon davon mithört, bis 600 ms Verzögerung), dazwischen eigene Beiträge gleich laut wie das Echo. Kein Wort der Gegenseite darf bei „Ich“ landen.

Der erste Lauf lädt Testaudio und Nemotron 3 (~150 MB, mit Prüfsumme) nach
`src-tauri\target\test-fixtures`. Bereits installierte Modelle der App werden nur gelesen,
Einstellungen und Verlauf bleiben unberührt. Am Ende stehen die Kennzahlen neben denen des
letzten Laufs, so fällt eine schleichende Verschlechterung auf.

| Variable | Wirkung |
|---|---|
| `$env:WHISPER_ISLAND_TEST_ASR = 'whisper-small'` | Anderes Spracherkennungsmodell testen |
| `$env:PLAYWRIGHT_CHANNEL = 'chrome'` | UI-Tests mit installiertem Chrome statt Chromium |

Lizenzen des Testaudios: AMI Meeting Corpus (CC BY 4.0), Gesprochene Wikipedia
„Bamberger Bierkrieg“ (CC BY-SA 4.0) und „Magic 8 Ball“ (CC BY-SA 3.0), Kennedy-Rede
gemeinfrei, Microsoft AEC Challenge (Nutzungsbedingungen laut Repo). Die Dateien werden
nicht mit ausgeliefert.

## Builds und Releases

Der Workflow [`.github/workflows/build.yml`](../.github/workflows/build.yml) baut auf
`windows-latest` den NSIS-Installer und eine portable Zip (Exe + VC++-Runtime-DLLs). Vorher
laufen TypeScript-Prüfung, UI-Tests und Rust-Unit-Tests; schlägt einer fehl, gibt es weder
Dateien noch Release. Die End-to-End-Tests mit Modellen laufen nur lokal.

Die Mac-App (`.dmg`, mit Rust-Unit-Tests vorab) baut ein eigener Job auf `macos-latest`, aber nur
auf Wunsch. Normale Builds und Releases enthalten nur Windows.

| Weg | So geht's |
|---|---|
| **Manuell** | `gh workflow run build.yml` (oder Actions → Build → *Run workflow*). Die Dateien hängen danach als Artifact am Lauf (`gh run download`). |
| **Release** | `git tag v0.2.0 && git push origin v0.2.0` baut mit dieser Versionsnummer und legt ein GitHub Release mit den Windows-Dateien an. |
| **Mac nachziehen** | `gh workflow run build.yml --ref v0.2.0 -f platform=macos` baut die `.dmg` und hängt sie an das bestehende Release. Das geht mit Tags, die diesen Workflow schon enthalten. |
| **Nur testen** | `-f platform=macos` auf einem Branch baut nur die Mac-App, `-f platform=beide` beide Versionen. |

Der Release-Job nutzt das GitHub-Environment `update-signing` (nur `main` und Versionstags). Sein Secret `WHISPER_BIRD_UPDATE_KEY` enthält den privaten Ed25519-Schlüssel im PKCS#8-PEM-Format. Nur der öffentliche Schlüssel liegt in `src-tauri/update-public-key.hex`. Die beiden Signaturkommentare am Ende der Release-Notizen nicht entfernen. Sie binden jeweils Tag, Plattform, Dateinamen, Länge und SHA-256. Den Schlüssel nicht einfach austauschen: Vor einer Rotation muss ein noch mit dem alten Schlüssel signiertes Übergangsrelease den neuen öffentlichen Schlüssel ausliefern.

## Aufbau

```
src-tauri/src/
  lib.rs          Start, Plugins, Fenster, Hintergrundaufgaben
  dictation.rs    Ablauf Aufnahme → Transkription → Enhance → Einfügen
  hotkeys.rs      Globale Shortcuts (handy-keys), Shortcut-Aufnahme
  asr.rs          transcribe-cpp: Modell laden, VAD-Zerlegung langer Audios
  enhance/        Prompts, llama-server-Verwaltung, CLI- und API-Anbieter
  editmenu.rs     Kontextmenü „Text bearbeiten“
  meeting.rs      Meeting-Aufnahme, Live-Transkript, Diarisierung, Notizen
  files.rs        Datei-/Ordner-Transkription
  insert.rs       Einfügen und Markierung auslesen
  platform/       Zwischenablage, Tastatureingaben, aktive App, Berechtigungen
    macos/        dasselbe für macOS, dazu NSPanel, Ton, Lautstärke, Shell-PATH
  audio/          Mikrofon, Loopback (WASAPI bzw. Process-Tap), Resampler, Decoder, Töne, Ducking
  overlay.rs      Floating Icon / Statuspille
  tray.rs         Tray- und Kontextmenü
  history.rs      Verlauf & Statistiken (SQLite)
src/
  App.tsx, pages/ Einstellungsfenster
  overlay/        Overlay-Fenster
  editmenu/       Kontextmenü-Fenster
tests/
  support/        Nachgebautes Backend mit Beispieldaten für UI-Tests und README-Bilder
```
