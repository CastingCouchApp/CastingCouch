# CastingCouch

Desktop-Suite für Creator-Workflows auf Windows und macOS: Live-Dashboard, OBS, Twitch, Spotify/YouTube Music, Alerts, Overlays, Stream Deck und Automatisierung — als Tauri-2-App (React/Tailwind/TanStack + Rust).

Aktuelle Version: siehe [`version.json`](version.json).

## Features

- Live-Dashboard mit Status für Stream, OBS, Twitch und Musik
- Twitch-Chat, EventSub-Ereignisse und Rollenkennzeichnung
- Spotify- und YouTube-Music-Steuerung inkl. Szenenmusik und Ducking
- OBS-Szenen, Audio, Profile und Stream-Steuerung
- Alerts, Canvas-Overlays (Editor + Browserquellen), Workflows und Stream-Deck-Anbindung
- Signierte In-App-Updates über GitHub Releases

## Voraussetzungen

- Node 18+ (CI: Node 22)
- Rust stable
- Plattform-Toolchain: Windows mit WebView2, macOS mit Xcode Command Line Tools
- Optional: PowerShell 7 (`pwsh`) für `build/Build-Tauri-Release.ps1`

## Schnellstart

```bash
make install   # npm-Abhängigkeiten (tauri-app + Canvas Overlay)
make dev       # Tauri + React Dev-Server
make test      # Overlay-, Frontend- und Rust-Tests
```

| Target | Bedeutung |
|--------|-----------|
| `make help` | Übersicht aller Targets |
| `make build` | Release-Binary ohne Installer |
| `make build-nsis` / `make build-dmg` | Windows-NSIS-Installer bzw. macOS-DMG |
| `make canvas` / `make canvas-dev` | Canvas Overlay bundlen bzw. Editor im Browser mit Hot-Reload |
| `make ci` | Overlay-Typecheck/-Tests + `make test` |
| `make release` | Installer nach `artifacts/tauri` (NSIS/MSI auf Windows, DMG auf macOS) |
| `make clean` | `artifacts/` entfernen |

## Projektstruktur

```
tauri-app/                    Tauri 2 (React-Frontend unter src/, Rust unter src-tauri/)
tauri-app/overlay/            Canvas Overlay (TypeScript/esbuild), Chat-Overlay, YouTube-Music-Bridge
tauri-app/src-tauri/crates/   ccs-core, ccs-modules, ccs-overlay-server, ccs-secrets
build/                        Release-Skripte (Tauri-Bundles, signierte Update-Manifeste)
profiles/, extension-packs/   Beispielprofile und Overlay-Erweiterungspakete
docs/                         Dokumentation (siehe docs/README.md)
artifacts/                    Build-Ausgabe (gitignored)
.agents/skills/               Agent-Skills (Cursor + Codex)
.github/workflows/            CI (Build, CodeQL) und Release
```

Architektur und Migrationshistorie: [`docs/architecture/TAURI-MIGRATION.md`](docs/architecture/TAURI-MIGRATION.md). Die frühere WPF/.NET-App wurde mit dem Cutover entfernt; Umstieg für bestehende Nutzer: [`docs/guides/TAURI-USER-MIGRATION.md`](docs/guides/TAURI-USER-MIGRATION.md).

## CI & Release

- **Build:** `.github/workflows/build.yml` — Overlay-Qualität, PowerShell-Syntax, npm audit sowie Tauri-Tests und -Bundles auf Windows und macOS
- **Release:** `.github/workflows/release.yml` — bei Tag `v*` oder manuell: NSIS/MSI (Windows), DMG (macOS), signierte `update-manifest-tauri-win.json`/`update-manifest-tauri-macos.json`, GitHub-Release

```bash
git tag "v<version>"          # <version> = version.json → version, z. B. 8.0.0-beta3
git push origin "v<version>"
```

Agent-gestützter Release-Flow: Skill `release` unter `.agents/skills/release/`.

## Dokumentation

Übersicht: [`docs/README.md`](docs/README.md)

## Hinweise

- Lokale Secrets (`.env`, private Schlüssel, Zertifikate) gehören nicht ins Repo
- Testdaten isoliert: `CASTINGCOUCH_DATA_ROOT=<Ordner>` setzen
