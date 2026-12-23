#!/usr/bin/env bash
# macOS-Zeile der Release-Notizen: mac-note.sh <Tag> <ja|nein: .dmg liegt bei>
# Muss eine einzige Zeile bleiben und mit **macOS** beginnen, build.yml ersetzt sie später.
set -euo pipefail
repo="https://github.com/$GITHUB_REPOSITORY"
if [[ "$2" == ja ]]; then
  echo "**macOS** (Apple Silicon, ab macOS 12): \`*_aarch64.dmg\`. Nicht notarisiert: Beim ersten Start einmal unter Systemeinstellungen → Datenschutz & Sicherheit → Trotzdem öffnen freigeben. Schritt für Schritt: [Installation auf dem Mac]($repo/blob/$1/docs/macos.md)."
  exit
fi
last=$(gh api "repos/$GITHUB_REPOSITORY/releases?per_page=100" \
  --jq '[.[] | select((.draft or .prerelease | not) and any(.assets[]; .name | endswith(".dmg")))][0].tag_name // empty')
echo "**macOS**: Dieses Release gibt es bisher nur für Windows.${last:+ Neueste Mac-Version: [${last#v}]($repo/releases/tag/$last).}"
