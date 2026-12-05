---
name: release
description: >-
  Führt den CastingCouch-Release-Flow (Tauri) aus: Änderungen committen,
  lokalen Test und Build babysitten, Versionsbump, erneut committen und pushen,
  CI online babysitten, GitHub-Release anlegen. Nutzen bei Release, Version
  bump, Tag, Ship, alpha-Release oder „Release machen“.
---

# Release (CastingCouch)

Führe den Flow strikt der Reihe nach aus. Bei Rot: fixen, erneut prüfen, erst dann weiter. Nicht überspringen.

## Fortschritt

```
Release Progress:
- [ ] 1. Alle Changes committen
- [ ] 2. Lokalen Test babysitten
- [ ] 3. Lokalen Build babysitten
- [ ] 4. Alles grün?
- [ ] 5. Release-Bump erzeugen
- [ ] 6. Changes noch mal committen und pushen
- [ ] 7. Online babysitten
- [ ] 8. Release anlegen
```

## Voraussetzungen

- Windows- oder macOS-Host mit Node 18+, Rust stable, `git`, `gh` (auth); `pwsh` für `build/Build-Tauri-Release.ps1`.
- Lokal entsteht nur das Paket des eigenen Betriebssystems (Windows: NSIS/MSI, macOS: DMG); das jeweils andere kommt aus der Tag-Pipeline.
- Secrets (`.env`, `*.pfx`, Keys) nie committen.

## 1. Alle Changes committen

1. `git status`, `git diff`, `git log -5 --oneline` parallel.
2. Sinnvolle Commits (Conventional Commits: `feat`/`fix`/`chore`/`docs`/`test`/`ci`).
3. Keine Secrets. Working tree danach clean (außer bewusst ausgelassene Dateien).
4. **Noch nicht pushen.**

## 2. Lokalen Test babysitten

```bash
make ci   # Overlay-Typecheck/-Tests + Frontend- und Rust-Tests
```

Bei Fehler: Ursache fixen → erneut testen → wiederholen bis grün. Keine Test-Abschaltung nur zum Grünmachen.

## 3. Lokalen Build babysitten

```bash
make release
# gleichwertig:
pwsh ./build/Build-Tauri-Release.ps1
```

Erzeugt unter `artifacts/tauri/`: auf Windows `CastingCouch-{version}-win-x64-setup.exe` / `…-win-x64.msi`, auf macOS `CastingCouch-{version}-macos.dmg`. Das Paket der anderen Plattform kommt aus dem CI-Job `tauri`; nicht so tun, als wäre es lokal gebaut.

Bei Fehler: fixen → erneut bauen → wiederholen bis grün.

## 4. Wenn alles grün

Nur wenn Schritt 2 und 3 grün sind: weiter. Sonst bei Schritt 2/3 bleiben.

## 5. Release-Bump erzeugen

Quelle der Wahrheit: `version.json` (`version` für Tag/Changelog, `tauriVersion` als SemVer für den Bundler).

Aktuelles Schema: SemVer ab `0.1.0` (neue Versionsreihe der Tauri-App seit dem Cutover); `version` und `tauriVersion` sind gleich. Vorabversionen bei Bedarf als `0.2.0-beta.1`.

1. Nächste Version ermitteln:
   - Default: Patch erhöhen (`0.1.0` → `0.1.1`)
   - Explizite User-Version hat Vorrang (z. B. `0.2.0`)
2. `version.json` (`version` + `tauriVersion`) anpassen; `pwsh ./scripts/sync-tauri-version.ps1` ausführen (schreibt `tauri.conf.json` und `tauri-app/package.json`).
3. Changelog anlegen: `docs/changelogs/CHANGELOG-<version>.md` mit kurzer Zusammenfassung der Änderungen seit dem letzten Release-Commit.
4. Keine anderen Dateien „auf Verdacht“ bump’en.

## 6. Changes noch mal committen und pushen

1. Bump + Changelog committen, z. B.:
   ```
   chore(release): bump version to <version>
   ```
2. Branch pushen: `git push -u origin HEAD` (bei Bedarf).
3. Kein Force-Push auf `main`/`master`.

## 7. Online babysitten

1. CI beobachten:
   ```bash
   gh run list --branch "$(git branch --show-current)" --limit 5
   gh run watch
   ```
2. Workflows: `Build` (`.github/workflows/build.yml`: Overlay, Skripte, Security, Tauri Win/macOS) und `CodeQL`.
3. Bei Rot: Logs holen → fixen → committen → pushen → erneut watchen, bis grün.
4. Keine Workflow-Änderungen nur zum Grünfärben; wenn nötig, User fragen.

## 8. Release anlegen

1. Tag setzen und pushen (löst `.github/workflows/release.yml` aus):
   ```bash
   git tag "v<version>"
   git push origin "v<version>"
   ```
2. Release-Workflow babysitten:
   ```bash
   gh run list --workflow release.yml --limit 3
   gh run watch
   ```
   Jobs: `version`, `tauri` (Windows NSIS/MSI + macOS DMG), `github-release` (signiert Manifeste, hängt alles an).
3. Prüfen, dass das GitHub Release Installer plus Manifeste enthält:
   ```bash
   gh release view "v<version>"
   ```
   Erwartet u. a.:
   - `CastingCouch-{version}-win-x64-setup.exe` und `CastingCouch-{version}-win-x64.msi`
   - `CastingCouch-{version}-macos.dmg`
   - `update-manifest-tauri-win.json`
   - `update-manifest-tauri-macos.json`
   Erforderliches Secret für signierte Updates: `UPDATE_SIGNING_KEY_PEM` (PEM-Inhalt des Private Keys).
4. Falls Tag-Workflow keinen Release erzeugt hat: mit `gh release create` nachziehen und Artifacts aus dem Run anhängen — nur wenn klar fehlt.

## Abbruchbedingungen

- Unklare Versionsentscheidung (Breaking vs. alpha) → nachfragen.
- Merge-Konflikte oder geheime Dateien im Diff → stoppen und melden.

## Kurz-Antwort am Ende

Melde knapp: Version, Commit-Hashes (Bump), CI-Status, Release-URL (`gh release view --json url -q .url`).
