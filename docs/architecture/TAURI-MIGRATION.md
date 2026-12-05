# Tauri-Migration — Status und Verträge

Stand: 5. Dezember 2026 — Cutover ausgeführt: Die Tauri-App ist das einzige Produkt, der WPF/.NET-Stack wurde aus dem Repository entfernt. Alle Pakete des verbindlichen Umfangs sind implementiert und automatisiert geprüft; die installierte macOS-Abnahme läuft über die [Checkliste](../guides/TAURI-ACCEPTANCE-CHECKLIST.md).

Aktueller Umsetzungs- und Abnahmestand: [`TAURI-FEATURE-PARITY.md`](TAURI-FEATURE-PARITY.md).
Verbindliches Arbeitsziel und nächste Meilensteine: [`TAURI-IMPLEMENTATION-PLAN.md`](TAURI-IMPLEMENTATION-PLAN.md).
Die folgende Bestandsaufnahme vom August beschreibt den Ausgangspunkt; ihre Stub- und Sidecar-Angaben sind historisch. Tauri startet inzwischen keinen .NET-Sidecar mehr.

Historische Agent-Prompts: [`TAURI-PHASE-PROMPTS.md`](TAURI-PHASE-PROMPTS.md). Für die aktuelle Fortsetzung gelten Umsetzungsplan und Feature-Matrix.

CastingCouch wurde strangler-artig von WPF/.NET 10 nach **Tauri 2** (Windows + macOS) portiert. `tauri-app/` ist der einzige Stack; der letzte WPF-Quellstand liegt in der Git-Historie, WPF-Dokumente unter [`../archive/wpf/`](../archive/wpf/).

## Isolierter Testbetrieb

`CASTINGCOUCH_DATA_ROOT=<Ordner>` ersetzt den Standard-Datenordner (z. B. für Abnahme- oder Smoke-Tests ohne Eingriff in echte Daten). Leer oder nicht gesetzt: OS-Standard (`CreatorControlSuite` unter dem lokalen App-Datenordner).

## Layout

```
tauri-app/
  src/                 React + Tailwind + TanStack (Router, Query, Table, Form)
  src-tauri/           Tauri-Host + Workspace-Crates
    crates/ccs-core
    crates/ccs-secrets
    crates/ccs-overlay-server
    crates/ccs-modules
  overlay/CanvasOverlay  Overlay-Frontend (vanilla TS, OBS-kompatibel, esbuild)
  overlay/ChatOverlay    Standalone-Chat-Overlay (`/chat`)
  overlay/ytmusic-bridge.js  YouTube-Music-Bookmarklet
  src-tauri/keys         Öffentlicher Update-Schlüssel
version.json             Versionsquelle (SemVer, neue Reihe ab `0.1.0`)
```

## Kommunikationsverträge

| Kanal | Zweck |
|-------|--------|
| Tauri `invoke` | Settings, Canvas-CRUD (Layout-Datei + Rollback), `open_overlay_editor`, Service-Status, Alerts |
| Tauri Events | `service-status`, `twitch-event`, `obs-scene`, `now-playing` → React Query Cache (15s-Poll-Fallback) |
| HTTP/WS `127.0.0.1:8765` | Overlay Editor/View/Solo, identische Routen wie Kestrel |

### Overlay-Routen (kompatibel)

`/health` `/ws` `/layout/{id}` `/data/overlay-data.json` `/canvas/*` `/editor` `/editor/{id}` `/view` `/view/{id}` `/w/{type}` `/extensions` `/assets` `/obs/video-settings` `/obs/preview` `/chat` `/chat/config` `/chat/history`

Mehrere Pfade sind in Tauri nur gemountet, nicht verhaltensgleich (501/204/Hardcode) — siehe Cutover-Blocker.

## Datenpfade

Gleicher Ordner wie die frühere WPF-App: `%LocalAppData%/CreatorControlSuite` bzw. `~/Library/Application Support/CreatorControlSuite`.
Datei: `settings.json` (SchemaVersion 2, PascalCase). Secrets: OS-Keyring statt DPAPI.

## Historischer Modul-Status (30. August 2026)

| Modul | Status |
|-------|--------|
| Overlay-Server (HTTP/WS) | Rust, Route-Contract-Tests, Layout-Store unter `Overlay/layouts`. **Stubs:** Asset-Upload, Extension-Install, `/obs/preview`, `/obs/video-settings` (kein Live-OBS), `/chat`, `/health`-Widget-Liste unvollständig |
| Settings/Paths/Lock/Logging | `ccs-core` |
| Secrets | `ccs-secrets` (keyring) |
| OBS WebSocket 5 Live-Connect | `ccs-modules` (Auth, GetSceneList/SetScene, Reconnect, `CurrentProgramSceneChanged` → Overlay-Hub). **Kein** `GetVideoSettings` / Screenshot, keine Sources/Audio/Stream-Steuerung |
| Twitch / Spotify | Twitch Device-Code + Helix `GET /users` + EventSub-WS (follow/sub/cheer/raid incoming). **Kein** Chat (`channel.chat.message`), Helix jenseits User. Spotify PKCE-OAuth + currently-playing |
| Alerts | Persistenz in `settings.json` (WPF-PascalCase `Alerts.Definitions`); Runtime-Queue → Overlay-Hub `app.alert` |
| Overlay Event Bridge | Hub-Publish als C#-`OverlayRealtimeEvent` (camelCase `source`/`type`/`at`/`summary`/`data`) |
| YouTube Music / Workflow / Agent | Sidecar-Fallback + dünne UI `/music` (Spotify + YTM) und `/workflow` (Schritt ausführen) |
| Updates | SHA-256 + RSA-Manifest-Verifier (`ccs-core::updates`); GitHub-Check + Download; Apply startet NSIS/MSI/DMG nach Backup; Tag-Pipeline in Phase 5 |
| Haupt-UI | Dashboard Live (OBS-Szene, Twitch-Login, Spotify Now Playing; Events + 15s-Fallback), Dienste (Connect/Login/Logout + Fehlerdetail), Musik (`/music`: Spotify always, YTM-Karte nur bei Sidecar healthy), Workflow (`/workflow`: Status + Schritt `workflow.*`), Overlay-Canvas-Tabelle (TanStack Table, Duplicate kopiert Layout, Editor-WebView auf `/editor/{id}`), Alerts-Library (TanStack Table), Settings-Formulare (General/OBS/Twitch/Spotify/Overlay/Branding, `data-theme` CSS-Tokens), Updates (Prüfen/RSA+SHA-256/Installer), About (Version, Datenpfad, Overlay-Health) |

## Historischer Sidecar (in Tauri entfernt)

Komplexe Rest-Module (YouTube Music, Workflow-Schritt, Multi-PC-Agent) bleiben in .NET, bis Rust-Parität steht.
Der Tauri-Host spawnt optional `CreatorControlSuite.CommandClient.exe --sidecar --port 18765` (Windows, Loopback-JSON), wenn `Sidecar.Enabled` oder `CCS_SIDECAR=1` gesetzt ist und die Binary existiert. macOS überspringt den Spawn. Vertrag: [`TAURI-SIDECAR.md`](TAURI-SIDECAR.md).

## Cutover (5. Dezember 2026)

Ausgeführt nach Nutzerentscheidung „WPF komplett entfernen“:

- Entfernt: alle C#-Projekte (`src/`), xUnit-/E2E-/Installer-Tests (`tests/`), WiX-Installer, `CreatorControlSuite.sln`, `Directory.*.props`, `global.json`, WPF-Build-Skripte und .NET-CI-Jobs.
- Verschoben: Canvas Overlay, Chat-Overlay und YouTube-Music-Bridge nach `tauri-app/overlay/`, Update-Public-Key nach `tauri-app/src-tauri/keys/`, Overlay-Pack-Fixtures in die Tests von `ccs-overlay-server`.
- CI: `build.yml` (Overlay, Skripte, Security, Tauri Win/macOS), `codeql.yml` (JavaScript/TypeScript + Rust), `release.yml` (nur Tauri-Bundles + signierte Tauri-Manifeste).
- Datenkompatibilität bleibt: gleicher Datenordner, `settings.json` Schema 2, Legacy-Import mit Vorschau.
- Bestehende WPF-Installationen erhalten kein automatisches Update mehr (kein `update-manifest.json`); Umstieg einmalig per Tauri-Setup, siehe [User-Guide](../guides/TAURI-USER-MIGRATION.md).

Nachweis nach dem Cutover (5. Dezember 2026, macOS):

- Lokal grün: Canvas-Overlay (Typecheck, 115 Tests, Bundle), Frontend (231 Tests, `tsc`, Vite-Build, Command-Contract-Check), `cargo test --workspace`.
- Release-Bundle (`tauri build --bundles app`) mit `CASTINGCOUCH_DATA_ROOT` gestartet: `/health`, `/editor/default`, `/view/default`, `/chat` (Chat-Overlay), `/canvas/shared/runtime.js`, `/canvas/editor/editor.js`, `/chat/config` und `/extensions` liefern 200 aus den nach `tauri-app/overlay/` verschobenen, eingebetteten Assets.
- Workflows strukturell geprüft (Job-Abhängigkeiten, Arbeitsverzeichnisse, Skript- und Lockfile-Pfade, keine .NET-Referenzen). Ausführung in GitHub Actions und der PowerShell-Skripte steht bis zum nächsten Push aus.

### Erster Cutover-Versuch (Phase 6, gestoppt 30. August 2026)

Damals nicht ausgeführt, weil Overlay/OBS/Twitch nicht feature-paritätisch waren. Die folgenden Blocker sind inzwischen behoben (siehe [Feature-Matrix](TAURI-FEATURE-PARITY.md)).

### Historische Blocker Overlay

| Route | Tauri | WPF |
|-------|-------|-----|
| `POST /extensions/install` | 501 | ZIP-Install |
| `DELETE /extensions/{id}` | 204, no-op | Uninstall |
| `POST /assets` | 501 | Bild-Upload |
| `DELETE /assets/{id}` | 204, no-op | Delete |
| `GET /obs/video-settings` | fest 1920×1080@60 | Live `GetVideoSettings` |
| `GET /obs/preview` | 204 | PNG Programmszene |
| `GET /chat` | HTML nur Titel | Standalone-Chat |
| `GET /chat/background` | 204 | Hintergrundbild |
| `GET /chat/history` | Datei oder `{messages:[]}`, kein Writer | `{events}` + Persistenz |
| `GET /data/overlay-config.json` | `{ok:true}` | echte Config oder `{}` |
| `GET /health` | Port immer 8765; Widget-Liste Teilmenge | Port aus Settings; volle Liste |

Weitere: kein EventSub-Chat ins Overlay; WS-Hello/Layout-PUT-Envelope weicht ab; Port-Änderung startet den Server nicht neu; `overlay-data.json` ohne Live-Writer.

### Historische Blocker OBS

Nur Auth, `GetSceneList`, `SetCurrentProgramScene`, Reconnect, Program-Scene → Hub. Fehlend für Overlay-Kern: `GetVideoSettings`, `GetSourceScreenshot` (Editor-Preview). Professional (Sources, Audio, Stream/Record, Scene Items, Automation) ist kein Cutover-Gate, aber unportiert.

### Historische Blocker Twitch

Kein `channel.chat.message` / delete / clear → Overlay-Chat tot. Helix nur `GET /users`. EventSub ohne Reconnect nach hartem Drop. React hört `twitch-event` nicht. Professional (Polls/Predictions/Rewards/Outgoing-Raid) ist kein Cutover-Gate.

### Vor erneutem Cutover (Kern, nicht Professional-Dashboard)

1. Overlay: Asset-Upload/Delete, Extension-Install/Uninstall, Live `/obs/video-settings` + `/obs/preview`, `/health`-Widgets = CanvasOverlay, Port nicht hardcoden.
2. Twitch: EventSub Chat + Fragments → Overlay-Hub; History-Writer im WPF-Format.
3. OBS: `GetVideoSettings` + `GetSourceScreenshot` live.

## Versionen

- Quelle: `version.json` (`version` = Release-/Tag-Version, `tauriVersion` = SemVer für Bundler)
- Neue Versionsreihe ab `0.1.0` (Nutzerentscheidung 5. Dezember 2026). Frühere Releases hießen `8.0.0-beta1`/`-beta2` (WPF); Installationen mit 8.0.0-beta.x erkennen 0.1.0 nicht als Update und werden einmalig neu installiert.
- Abgeleitet: `tauri-app/src-tauri/tauri.conf.json` und `tauri-app/package.json`
- Sync: `./scripts/sync-tauri-version.ps1`
