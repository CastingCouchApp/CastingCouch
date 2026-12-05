## Learned User Preferences

- Antworten auf Deutsch, kurz und direkt.
- Agent-Skills so ablegen, dass Cursor und Codex denselben Skill nutzen (canonical unter `.agents/skills/`, Kompatibilität über Symlinks).
- Overlay-Widget-Skill (`.agents/skills/overlay-widget/`) stets mitpflegen, wenn sich der Ablauf oder die Dateien zum Einführen von Overlay-Widgets/Shapes ändern. Effect-Modifier: `.agents/skills/overlay-effect/`; ZIP-Packs: `.agents/skills/overlay-extension-pack/`.
- Overlay-Widgets/Shapes mit maximaler Flexibilität: viele Design-Variants, Size-Presets und Config-Props (`colorProp`/`fontProp`/`featureSection`); Layout-Padding konfigurierbar; App generell erweiterbar halten.
- Overlay-Effects: Content- und Box/Container-Targets; nur Effekte anbieten, die im aktuellen Target greifen; Animationen dürfen den Content-Modus nicht überschreiben.
- Overlay-Editor: Raster immer im Vordergrund, Default-Zellen am Canvas-Seitenverhältnis (z. B. 32×18 bei 16:9); Settings-Controls einheitlich stylen (Zahlenfelder/Checkboxen analog Inner-Glow); Color-Input mit Expand-Handle und rechtbündiger Historien-Palette.
- Die App wird testgetrieben (TDD) entwickelt: zuerst Tests schreiben, dann Implementation; Änderungen ohne passende Tests vermeiden.
- Projektdokumentation unter `docs/` halten und thematisch in Unterordner sortieren; Changelogs unter `docs/changelogs/`.
- Root soll schlank bleiben (`README.md`); offene Docs und Notizen nicht im Repo-Root lassen.
- Lokal (macOS) sind Tests und Builds der Tauri-App möglich; Windows-Pakete und Release über CI.



## Learned Workspace Facts

- CastingCouch ist eine Tauri-2-Desktop-App (Windows + macOS) unter `tauri-app/` (React/Tailwind/TanStack, Rust-Crates `ccs-core`/`ccs-overlay-server`/`ccs-modules`/`ccs-secrets`); der frühere WPF/.NET-Stack wurde beim Cutover (Dezember 2026) entfernt, WPF-Docs liegen unter `docs/archive/wpf/`. Datenformate der WPF-App (`settings.json` Schema 2, Layouts, Chat-History) bleiben kompatibel. CI: Overlay-, Skript-, Security- und Tauri-Jobs (Win/macOS).
- GitHub-Remote: `CastingCouchApp/CastingCouch`.
- Versionsquelle ist `version.json` (`version` + SemVer `tauriVersion`, Sync via `scripts/sync-tauri-version.ps1`); Changelogs liegen als `docs/changelogs/CHANGELOG-<version>.md`.
- Architektur-Doku: `docs/architecture/TAURI-MIGRATION.md`; Overlay-HTTP bleibt `127.0.0.1:8765`; isolierte Testdaten über `CASTINGCOUCH_DATA_ROOT`.
- Build-Ausgabe unter `artifacts/`; lokale Kurzbefehle über `Makefile` (`install`/`dev`/`test`/`build`/`canvas`/`canvas-dev`/`ci`/`release`).
- Release: `.github/workflows/release.yml` (Tags `v*` / manuell) — Tauri (`Build-Tauri-Release.ps1`, NSIS/MSI/DMG) plus signierte Manifeste.
- Release-Skill canonical: `.agents/skills/release/`; Symlinks unter `.cursor/skills/release` und `.codex/skills/release`.
- Overlay-Widget-Skill canonical: `.agents/skills/overlay-widget/`; Effect-Skill: `.agents/skills/overlay-effect/`; Extension-Pack-Skill: `.agents/skills/overlay-extension-pack/` (Symlinks unter `.cursor/skills/` und `.codex/skills/`).
- Canvas Overlay ist TypeScript unter `tauri-app/overlay/CanvasOverlay/` (eigene `vitest.config.mjs`); Bundle via esbuild (`npm run build` bzw. `npm run build:overlay` in `tauri-app`), eingebettet durch `ccs-overlay-server/build.rs`; generierte Bundles (`runtime.js`/`editor.js`/…) sind gitignored; Chat-Overlay und YouTube-Music-Bridge liegen unter `tauri-app/overlay/`; Browser-Dev mit Hot-Reload und Overlay-Server-Simulation via `make canvas-dev` bzw. `npm run dev` (Default-Port 8765).
- Release-Artefakte: NSIS/MSI/DMG und `update-manifest-tauri-win.json`/`update-manifest-tauri-macos.json` via `build/New-UpdateArtifacts.ps1` (`-ManifestFileName`); In-App-Updates über GitHub Releases (`ccs-core::updates`); Public Key unter `tauri-app/src-tauri/keys/`, CI-Secret `UPDATE_SIGNING_KEY_PEM`.
- Docs-Struktur: `docs/architecture/`, `modules/`, `releases/`, `changelogs/`, `operations/`, `guides/`, `assets/brand/`, `archive/wpf/` (Index: `docs/README.md`).
- `.gitignore` deckt `artifacts/`, Secrets (`.env`, `*.pfx`/`*.pem`) und `.cursor/hooks/state/` ab; `keys/README.txt` und `*-public.pem` bleiben versionierbar, Codex-Skills unter `.codex/skills/` ebenfalls.
