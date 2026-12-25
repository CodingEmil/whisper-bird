<!-- Bilder: `bun run shots` (Bildschirmfotos) und `python scripts/readme-art.py` (Hero), siehe docs/entwicklung.md -->

<p align="center">
  <img src="docs/readme/hero.svg" alt="Whisper Bird: Der Eisvogel singt eine Wellenform, die in einem Textfeld zu einer Nachricht wird. Sprechen statt tippen, in jeder App, auf deinem Rechner." width="100%">
</p>

<p align="center">
  <a href="https://github.com/CodingEmil/whisper-bird/releases/latest"><img alt="Neueste Version" src="https://img.shields.io/github/v/release/CodingEmil/whisper-bird?style=flat-square&label=Version&labelColor=1F323A&color=7FE0C7"></a>
  <img alt="Windows 10 und 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-D2CDC2?style=flat-square&labelColor=1F323A">
  <img alt="macOS ab 12 auf Apple-Chips, Vorschau" src="https://img.shields.io/badge/macOS-Vorschau-D2CDC2?style=flat-square&labelColor=1F323A">
  <a href="LICENSE"><img alt="MIT-Lizenz" src="https://img.shields.io/badge/Lizenz-MIT-F6B070?style=flat-square&labelColor=1F323A"></a>
</p>

<h3 align="center">
  <a href="https://github.com/CodingEmil/whisper-bird/releases/latest">Herunterladen</a>
  &nbsp;·&nbsp; <a href="#loslegen">Loslegen</a>
  &nbsp;·&nbsp; <a href="#was-drinsteckt">Funktionen</a>
  &nbsp;·&nbsp; <a href="#was-deinen-rechner-verlässt">Datenschutz</a>
  &nbsp;·&nbsp; <a href="docs/entwicklung.md">Mitbauen</a>
</h3>

<br>

Whisper Bird tippt für dich. Drück <kbd>Strg</kbd> + <kbd>Umschalt</kbd> + <kbd>Leertaste</kbd>,
sprich, drück noch einmal: Der Text steht dort, wo dein Cursor ist, in Outlook, Slack, VS Code oder
jeder anderen App. Die Spracherkennung läuft auf deinem Rechner, ohne Konto und ohne Abo.

<p align="center">
  <img src="docs/readme/app.webp" alt="Die Übersicht von Whisper Bird während einer Aufnahme, darunter die schwebende Pille mit Wellenform und Stopp-Knopf." width="92%">
</p>

## Loslegen

1. **Laden.** Unter [Releases](https://github.com/CodingEmil/whisper-bird/releases/latest) die Datei für dein System nehmen:

   | System | Datei |
   |---|---|
   | Windows 10/11 | `…_x64-setup.exe` |
   | Windows, ohne Installation | `…_x64-portable.zip` |
   | Mac mit Apple-Chip, ab macOS 12 | `…_aarch64.dmg`, danach der [Anleitung für den Mac](docs/macos.md) folgen |

   Mac-Versionen erscheinen seltener. Fehlt die `.dmg` im neuesten Release, steht dort ein Link zur letzten Mac-Version.

2. **Modell wählen.** Beim ersten Start schlägt die App Parakeet Ultra vor (740 MB). Das passt für die meisten.
3. **Sprechen.** Cursor in ein Textfeld, Shortcut drücken, reden, Shortcut drücken. <kbd>Esc</kbd> bricht ab.

> [!NOTE]
> **Windows warnt beim ersten Start?** Der Installer trägt kein gekauftes Zertifikat, deshalb meldet
> sich SmartScreen. Über *Weitere Informationen → Trotzdem ausführen* geht es weiter. Außerdem
> braucht Whisper Bird einen Grafiktreiber mit Vulkan. Aktuelle Treiber von AMD, NVIDIA und Intel
> bringen ihn mit.

## Was drinsteckt

### Diktieren, wo du gerade bist

<p align="center">
  <img src="docs/readme/pille.webp" alt="Die Pille in vier Zuständen: Aufnahme mit Wellenform, Transkribieren, Verbessern, fertig." width="100%">
</p>

Während du sprichst, singt der Vogel in einer kleinen Pille mit. Sie nimmt nie den Fokus und lässt
sich überallhin ziehen.

- **Umschalten, halten oder beides:** Shortcut antippen oder wie ein Funkgerät gedrückt halten.
- **Eigene Wörter:** Namen und Fachbegriffe, die sonst falsch ankommen, korrigiert Whisper Bird selbst.
- **Snippets:** „Meine Signatur“ sagen, und der ganze hinterlegte Text steht da.
- **Rücksichtsvoll:** Deine Zwischenablage bleibt, wie sie war, und die Musik wird auf Wunsch leiser, solange du sprichst.

### Enhance: gesprochen, aber wie geschrieben

Aus einem gesprochenen Satz wird ein geschriebener. Füllwörter, Versprecher und fehlende Satzzeichen
verschwinden, und die Form passt zur App, in der du schreibst.

| Gesprochen | Eingefügt |
|---|---|
| hallo tom äh passt dir mittwoch nein donnerstag um zehn ich bringe die unterlagen mit | Hallo Tom,<br><br>passt dir Donnerstag um 10 Uhr? Ich bringe die Unterlagen mit.<br><br>Viele Grüße |

Enhance läuft lokal mit Gemma 4, über eine KI-CLI, die du schon hast (Claude Code, Codex, Gemini CLI,
Pi, Copilot CLI), oder über jede OpenAI-kompatible API. Klappt es einmal nicht, fügt Whisper Bird den
unveränderten Text ein. Verloren geht nichts.

### Text bearbeiten, in jeder App

<img src="docs/readme/bearbeiten.webp" alt="Das Menü „Text bearbeiten“ mit markiertem Text und Aktionen wie Verbessern, Kürzen und Übersetzen." width="46%" align="right">

Text markieren, <kbd>Strg</kbd> + <kbd>Umschalt</kbd> + <kbd>E</kbd> drücken und wählen: verbessern,
kürzen, Ton ändern, als Liste, übersetzen.

Oder du sagst einfach, was passieren soll. Das Ergebnis ersetzt die Markierung, sobald du
einverstanden bist.

Die Aktionen im Menü kannst du ändern und eigene ergänzen.

<br clear="right">

### Meetings: wer hat was gesagt?

<p align="center">
  <img src="docs/readme/meeting.webp" alt="Ein aufgezeichnetes Meeting mit drei Sprechern und automatischen Notizen: Zusammenfassung, Entscheidungen, Aufgaben." width="92%">
</p>

- **Beide Seiten:** nimmt Mikrofon und PC-Audio auf, egal ob Teams, Zoom oder Browser. Ein Bot im Meeting ist nicht nötig.
- **Live mitlesen**, danach trennt Whisper Bird bis zu acht Stimmen. Du bist am Mikrofon automatisch „Ich“.
- **Notizen auf Knopfdruck:** Zusammenfassung, Entscheidungen und Aufgaben, als Text oder PDF.

> [!IMPORTANT]
> Hol dir das Okay aller Beteiligten, bevor du ein Gespräch aufnimmst. Ohne Einwilligung kann die
> Aufnahme strafbar sein, auch in Deutschland.

### Und im Alltag

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/verlauf.webp" alt="Der Verlauf, nach Tagen gruppiert, mit Suche und Filtern.">
      <b>Verlauf</b><br>
      Alles Diktierte nach Tagen, mit Suche und Filtern. Doppelklick kopiert.
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/statistik.webp" alt="Statistiken: Wörter, gesprochene Zeit, gesparte Zeit und ein Diagramm der letzten 30 Tage.">
      <b>Statistiken</b><br>
      Wörter, Tempo, Sprachen und wie viel Zeit du gegenüber dem Tippen sparst.
    </td>
  </tr>
</table>

Dazu kommen **Dateien** (Audio, Video oder ganze Ordner aufs Icon ziehen, pro Aufnahme entsteht eine
Textdatei), automatisches Enter in ausgewählten Apps, Autostart und eine Oberfläche auf Deutsch und
Englisch.

## Welches Modell?

| Modell | Größe | Sprachen | Tempo | Genauigkeit | Nimm es, wenn … |
|---|--:|--:|:--|:--|---|
| **Parakeet Ultra** (Standard) | 740 MB | 25 | ●●●●● | ●●●●● | du in einer europäischen Sprache diktierst |
| Parakeet English | 731 MB | 1 | ●●●●● | ●●●●● | du nur Englisch diktierst |
| Canary 1B v2 | 1,1 GB | 25 | ●●●●○ | ●●●●● | Parakeet bei dir Wörter verfehlt |
| Cohere Transcribe 2 | 2,4 GB | 14 | ●●○○○ | ●●●●● | es bei Meetings und Dateien auf jedes Wort ankommt (GPU nötig) |
| Qwen3-ASR 1.7B | 2,2 GB | 30 | ●●○○○ | ●●●●● | du Chinesisch, Japanisch oder Koreanisch sprichst |
| Whisper Large v3 Turbo | 886 MB | rund 100 | ●●●○○ | ●●●●○ | deine Sprache sonst fehlt |

Weitere Modelle, darunter kleine Whisper-Varianten für schwache Rechner, stehen in der App. Für
Diktat und Meetings lässt sich je ein eigenes wählen. Wer einen Server hat, bindet ihn als
OpenAI-kompatible Remote-Spracherkennung ein.

## Was deinen Rechner verlässt

Mit den Standardeinstellungen: nichts, was du sagst oder schreibst.

| Wann | Was | Wohin |
|---|---|---|
| Diktat, Dateien, Meetings, Enhance lokal | nichts | |
| Modell oder Laufzeit laden | die Anfrage nach der Datei | Hugging Face, GitHub |
| Suche nach Updates (abschaltbar) | die Anfrage nach der neuesten Version | GitHub |
| Remote-Spracherkennung, wenn du sie einrichtest | Aufnahme und eigene Wörter | dein gewählter Dienst |
| Enhance per CLI oder API, wenn du es einrichtest | der Text, der Name der App und eigene Wörter | dein gewählter Anbieter |

Einstellungen, Verlauf und Meetings liegen unverschlüsselt in deinem Benutzerordner, auch hinterlegte
API-Schlüssel:

| | Windows | macOS |
|---|---|---|
| Daten | `%APPDATA%\dev.emil.whisper-island` | `~/Library/Application Support/dev.emil.whisper-island` |
| Protokolle | `%LOCALAPPDATA%\dev.emil.whisper-island\logs` | `~/Library/Logs/dev.emil.whisper-island` |

## Wenn etwas klemmt

<details>
<summary><b>Der Text wird nicht eingefügt</b></summary>

<br>

Manche Apps blockieren das Einfügen. Stell unter **Erweitert → Methode** auf „Tippen simulieren“ um.
Dein Diktat ist nicht weg, es steht im Verlauf.

</details>

<details>
<summary><b>Der Shortcut reagiert nicht</b></summary>

<br>

Vielleicht belegt ihn schon ein anderes Programm. Leg unter **Shortcuts** einen anderen fest. Auf dem Mac
fehlt oft die Freigabe für die Bedienungshilfen, [so stellst du sie wieder her](docs/macos.md#shortcuts-funktionieren-nach-einem-update-nicht).

</details>

<details>
<summary><b>Die Erkennung ist langsam</b></summary>

<br>

Unter **Modelle → Beschleunigung** steht, welche Geräte Whisper Bird findet. Taucht deine Grafikkarte
dort nicht auf, hilft meist ein aktueller Treiber. Ohne GPU sind Parakeet Ultra oder die kleinen
Whisper-Modelle die beste Wahl.

</details>

<details>
<summary><b>Wie funktionieren Updates?</b></summary>

<br>

Unter Windows sucht, lädt und installiert die App Updates selbst. Sie nimmt nur Pakete an, die mit
dem Schlüssel des Projekts signiert sind (seit Version 0.2.7). Auf dem Mac meldet sie eine neue
Version, installiert wird sie [von Hand](docs/macos.md#auf-eine-neue-version-updaten).

</details>

Nichts dabei? Schreib ein [Issue](https://github.com/CodingEmil/whisper-bird/issues) mit dem Protokoll
aus **Erweitert → Log-Ordner öffnen**. Sieh es vorher durch: Diktate schreibt Whisper Bird nicht hinein,
aber Dateipfade und Fehlertexte von KI-Diensten können Privates enthalten.

## Mitbauen

Whisper Bird besteht aus Rust mit Tauri 2 und React mit TypeScript.

```sh
bun install
bun run tauri dev
```

Voraussetzungen, Tests, Releases und der Aufbau des Codes stehen in
[docs/entwicklung.md](docs/entwicklung.md), die Regeln der Oberfläche in [design.md](design.md).

## Danke

Whisper Bird baut auf der Arbeit anderer auf: Audioaufnahme, Hotkeys und Spracherkennung kommen aus
dem [Handy](https://github.com/cjpais/Handy)-Projekt (`handy-recorder`, `handy-keys`,
`transcribe-cpp`), das auch Vorbild für die Mac-Version war. Enhance läuft lokal über
[llama.cpp](https://github.com/ggml-org/llama.cpp), die schwebenden Fenster auf dem Mac über
[tauri-nspanel](https://github.com/ahkohd/tauri-nspanel).

Der Code steht unter der [MIT-Lizenz](LICENSE). Die Lizenzen aller Modelle und Bibliotheken stehen in
[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) und in der App unter **Hilfe & Info**.

<br>

<p align="center">
  <img src="docs/readme/bird.svg" alt="" width="56"><br>
  <sub>Lokal gebaut, lokal gesprochen.</sub>
</p>
