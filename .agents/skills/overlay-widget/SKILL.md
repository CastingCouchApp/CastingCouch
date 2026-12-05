---
name: overlay-widget
description: >-
  Führt ein neues Canvas-Overlay-Widget (oder Shape) in die Creator Control
  Suite ein: TDD, TypeScript-Module unter CanvasOverlay/src, co-located CSS,
  Editor-Props (Tabs Layout/Widget/Effekte/Animationen; contentSection/lookSection/
  styleSection/advancedSection; prop-row Controls), list_widget_types, App-URL-Combo,
  Docs und Tests. Nutzen bei neuem Overlay-Widget, Canvas-Widget, Solo-Widget
  `/w/…`, Frame/Shape. Für Effect-Modifier → overlay-effect; für ZIP-Packs →
  overlay-extension-pack.
---

# Overlay-Widget einführen

Canvas-Overlays sind **kein** separates HTML pro Karte. Built-in Widgets leben
als TypeScript-Module unter `CanvasOverlay/src/shared/widgets/<name>/`, werden
per esbuild nach `shared/runtime.js` gebündelt und embedded ausgeliefert.

TDD: zuerst Tests, dann Implementation. Keine Widget-Änderung ohne passende Assertions.

## Fortschritt

```
Overlay Widget Progress:
- [x] 1. Typ/Daten/Props klären (Inhalt/Look/Stil/Erweitert; color/font; bool-Keys)
- [x] 2. Tests (rot) — Bundle-Symbole + list_*_types
- [x] 3. shared/widgets/<name>/ oder shapes/<name>/ + co-located CSS
- [x] 4. list_widget_types / list_shape_types (assets.rs)
- [x] 5. editor/props (sync-props oder panels/<name>/) + Palette — Sections + Controls
- [x] 6. npm run build (CanvasOverlay)
- [x] 7. App Solo-URL-Combo
- [x] 8. Docs
- [x] 9. Tests grün
```

<!-- Last widget: chat (configurable + twitch colors + persistence + clear/delete) -->

## Architektur

| Rolle | Pfad |
|-------|------|
| Widget-Modul | `CanvasOverlay/src/shared/widgets/<name>/` |
| Shape-Modul | `CanvasOverlay/src/shared/shapes/<name>/` |
| Frame (unified) | `shapes/frame/` — Typ `frame`, Prop `mode` (+ Legacy `frame.*`) |
| Editor-Panel | `CanvasOverlay/src/editor/props/` (+ ggf. `panels/<name>/`) |
| Controls | `…/editor/controls/` (`numProp`, `textProp`, `selectProp`, `boolProp`, `fontProp`, `colorProp`) |
| Sections | `…/editor/sections/prop-section.ts` (`contentSection` / `lookSection` / `styleSection` / `advancedSection`, `featureSection`) |
| Tabs | Layout / Widget / Effekte / Animationen (`inspector-tabs.ts`, `sessionStorage` `ccs-props-tab`) |
| Bundle | `shared/runtime.js`, `editor/editor.js` (generiert, **nicht** versioniert) |
| Look | `shared/styles.css` / `editor/editor.css` (gebündelt, **nicht** versioniert) |
| Shell-CSS | `…/editor/editor-shell.css` (Inspector-Rows, `.ccs-check`, Sections) |
| Whitelist | `tauri-app/src-tauri/crates/ccs-overlay-server/src/assets.rs` (`list_widget_types` / `list_shape_types`) |
| Build | `tauri-app/overlay/CanvasOverlay/` → `npm run build` (auch über `npm run build:overlay` in `tauri-app`) |

URLs: Canvas `/view/{id}`, Editor `/editor/{id}`, Solo Widget `/w/{type}`, Solo Shape `/w/shape/{type}`.

Naming: Typ **lowercase** / `kebab-case`; CSS-Prefix **`ccs-`**; keine Standalone-HTML-Module.

## Inspector-Design (Pflicht)

Affinity-artiger Cool-Gray-Inspector. Alle Widget-Props landen im Tab **Widget**.

### Tabs

| Tab | Inhalt |
|-----|--------|
| **Layout** | Typ, Position & Größe (`propSection("geometry", …, true)` collapsed; inkl. **Padding** auf Item-Ebene), Gesperrt |
| **Widget** | Widget-/Shape-Props (Sections unten) |
| **Effekte** | `renderEffectsPanel` — **flach**, kein äußerer `propSection("Effekte")` |
| **Animationen** | `renderAnimationsPanel` — **flach**, kein äußerer `propSection("Animationen")` |

`[hidden]` an Form/Panes braucht `display: none !important` (Author-`display:flex` überschreibt sonst `hidden`).

### Sections im Widget-Tab

Reihenfolge und Defaults:

| Helper | Titel | Default |
|--------|-------|---------|
| `contentSection(id)` | Inhalt | **offen** |
| `lookSection(id)` | Look (Variant/Size) | **offen** |
| `styleSection(id)` | Stil (Farben/Fonts/Abstände) | **zugeklappt** |
| `advancedSection(id)` | Erweitert (Toggles/Extras) | **zugeklappt** |

Layout-Geometrie bleibt im Layout-Tab collapsed. Session-State: `ccs-prop-section:<id>`.

### Controls — einheitliches Row-Layout

Alle Controls nutzen `.ccs-prop-row` (**Label 88px | Control**), analog zu Zahlen:

- `numProp` → Label \| Slider \| Wert (`.ccs-num-prop`, 3 Spalten)
- `textProp` / `selectProp` / `fontProp` → Label \| Input/Select
- `colorProp` → Label \| Expand-Handle \| Picker+Text; Swatches rechtsbündig erst nach Expand (Handle links neben Picker). Oben **Historie** (`localStorage` `ccs-color-history`, max. 12, MRU), darunter Presets.
- `boolProp` → Label \| Checkbox (`.ccs-check`)

**Keine** vertikal gestapelten `<label>Text<input>` mehr für neue Props. Keine Freitext-Farbe/Font.

### Checkboxen

- Klasse **`.ccs-check`** (14×14, Cool-Gray-Rahmen, Akzent `#4a90d9` wie Tabs).
- Einfache On/Off-Flags → **`boolProp`** (auch in **Erweitert**), nicht `featureSection`.
- `featureSection` nur wenn Unterfelder existieren (z. B. Sticker Bob mit Amplitude); Header ebenfalls Label \| Checkbox (`.ccs-prop-row`).
- Settings bleiben erhalten wenn aus (`enabledKey`).

### Anti-Patterns (UI)

- `featureSection` für einfache Bools (sieht anders aus als `boolProp` / „Inner Glow“)
- Äußerer „Effekte“-/„Animationen“-`propSection` im jeweiligen Tab
- Abweichende Checkbox-Styles ohne `.ccs-check`
- Props ohne `.ccs-prop-row` (außer Effect-/Animation-Karten-Header)

## Settings-Conventions (kurz)

- Gruppen: `contentSection` / `lookSection` (offen), `styleSection` / `advancedSection` (zugeklappt).
- Farben → `colorProp`, Schriften → `fontProp`.
- Item-Effekte **nicht** als Widget-Props — Effects-Panel / `overlay-effect` / Packs.
- Palette: kategorisiert (`Live`, `Interaktion`, `Content`, `Community Widgets`, `Hintergrund`, `Frames`, `Masken`, `Deko`) + Suche (`#paletteSearch`, filtert Label/Typ/Kategorie/Keywords). Hover auf Karte → Live-Vorschau mit Demodaten (`palette-preview.ts` + `palette-demo.ts`, `paintItemContent`). Community-Widgets (z. B. `fruppis-landadel`) unter **Community Widgets**.

### Goal-Bar-Synchronisation

- Twitch-Goals sind die zentrale Voreinstellung für `goal-bar`: neue Items ohne explizites `label`/`target` lesen `twitch.*GoalState` aus den Overlay-Daten.
- Beim Speichern unter **Dienste → Twitch → Streamziele** müssen vorhandene `goal-bar`-Items in **allen** Canvas-Layouts über `OverlayLayoutStore::synchronize_goals` aktualisiert werden.
- Zu synchronisieren: `label`, `target`; ein gespeichertes `current`-Override wird entfernt, damit aktuelle Follower-/Sub-/Bits-Werte wieder aus Twitch kommen.
- Umsetzung: `OverlayLayoutStore::synchronize_goals` (`ccs-overlay-server/src/layout_store.rs`), aufgerufen aus `save_twitch_goals` (`src-tauri/src/lib.rs`); geänderte Layouts werden gespeichert und über den Hub publiziert, damit laufende Overlay-Views und der Editor sofort aktualisieren.

## Build

```bash
cd tauri-app/overlay/CanvasOverlay
npm install
npm run build
# Browser-Dev mit Hot-Reload + Overlay-Server-Simulation (ohne App):
npm run dev   # → http://127.0.0.1:8765/editor/default
# oder aus Repo-Root: make canvas-dev
```

`tauri-app/src-tauri/crates/ccs-overlay-server/build.rs` bettet die gebauten Bundles ein; vor `cargo test`/`tauri build` daher `npm run build` ausführen.
Die Bundles (`runtime.js`, `editor.js`, …) sind gitignored — nur `src/` und Build-Config committen.

## Verifikation

```bash
cd tauri-app/overlay/CanvasOverlay && npm run typecheck && npm test
cd tauri-app/src-tauri && cargo test -p ccs-overlay-server
```

Relevante Vitest-Suites: `prop-section-defaults`, `prop-row-layout`, `checkbox-style`, `inspector-tabs`.

## Anti-Patterns

- Gottfile erweitern statt `widgets/<name>/`
- Farbe/Font als `textProp`
- Effekt-Logik in Widget-`update` hardcoden
- Alias wie `spotify` in `list_widget_types` listen

## Spezial: Cutout (`shape.cutout`)

Transparenz-Loch über SVG-Luminanz-Maske (`applyCutoutStackMask`): wrappt bereits gemalte
Items in `.ccs-cutout-stack` und stanzt `radius`-abgerundete Löcher. Modul: `shapes/cutout/`.
Im Editor Hatch auf dem Placeholder-Item; Live-View bleibt klar (kein schwarzes Fill).
Nicht `destination-out` — bricht in OBS/CEF-Compositing oft zu opakem Schwarz.

## Weiterführend

- Effects: Skill `overlay-effect`
- ZIP-Packs: Skill `overlay-extension-pack`
- Docs: `docs/modules/OVERLAY-EDITOR.md`, `OVERLAY-SYSTEM.md`


## Tauri-Host und Distribution

### Chat-Konfiguration und laufende Clients

- Globale Chat-Darstellung bleibt unter `Overlay.Chat` gespeichert; `/chat/config` liefert die normalisierte camelCase-Projektion, niemals den lokalen Bildpfad. Rust-Projektion: `ccs-overlay-server/src/chat_config.rs`; React-Bedienung: `features/settings/ChatAppearanceSettings.tsx`. Unbekannte/raw Legacy-Felder nicht durch Anzeige-Defaults überschreiben.
- Nach erfolgreicher Änderung der Chat-Einstellungen veröffentlicht der Tauri-Host `app.chat.config` mit dem bestehenden App-Envelope. Das Ereignis ist ein Reload-Hinweis; Standalone (`ChatOverlay/chat.js`) und gemeinsame Runtime (`shared/runtime/create-runtime.ts`) laden `/chat/config` erneut. Ausdrückliche Widget-Props behalten Vorrang. Veraltete Antworten dürfen einen neueren Stand nicht ersetzen.
- `enabled=false` blendet alle Chat-Varianten aus. Moderationsereignisse müssen weiterhin gespeicherte/zwischengespeicherte Nachrichten entfernen. History-Antworten, deren Anfrage vor einer Moderationsänderung begann, dürfen gelöschte Nachrichten nicht wieder einfügen.
- Chat-History: Das (aus der WPF-App übernommene) Dateiformat ist eine JSON-Liste; Rust liest diese und den früheren nativen `events`-Envelope, schreibt die Liste und erhält Zusatzfelder der Nachrichten. Die Hub-Kapazität folgt dem größten Chat-`maxLines` aus **allen** Layout-Dateien (mindestens 160, maximal 2000); JSON-Zahlen und Zahlstrings sind zulässig. HTTP-/Editor-WebSocket-/native Canvas-Schreibpfade verwenden `OverlayLayoutStore::with_hub`, damit Änderungen sofort dieselbe Kapazität aktualisieren. Read-only Zugriffe können weiterhin `new` verwenden. `maxBufferedMessages` in `/chat/config` ist der tatsächliche Laufzeitwert; alte Settings werden dadurch nicht umgeschrieben.
- Gemeinsame Client-Runtime: Puffer an Hub-/lokale Widget-Kapazität anpassen, keine feste 200er-Grenze. Große Verläufe über `widgets/chat::restoreChatHistory` wiederherstellen: Commands/Events zuerst filtern, nur sichtbare letzte Zeilen rendern und einmal abschließend trimmen/scrollen. Zusätzliche Verträge: `ccs-overlay-server/tests/chat_history_contract.rs` und `tests/live_state.rs` (Legacy-Datei, echte HTTP-/WebSocket-Grenzen, Neustart, Pfadwechsel und Schreibfehler).
- `ccs-overlay-server/src/chat_history.rs` stellt `ChatHistoryBuffer` für Speicherung/Deduplizierung/Moderation bereit. Overlay verwendet die layoutabhängige Kapazität mit Dateibindung; der native Appchat unter `OverlayEventBridge` verwendet eine unabhängige Instanz mit 500 Nachrichten ohne Datei. Moderationsänderungen in diesem gemeinsamen Modul prüfen; nicht zwei unterschiedliche Bereinigungsregeln implementieren. App-Snapshots heißen `twitch_chat_feed`/`twitch_event_feed`; Overlay-Verträge und das frühere `chat_history` bleiben erhalten.
- Tests: `chat-config-runtime`, `standalone-chat-config` und `chat-entrypoints` im Canvas-Projekt, native IPC in `src-tauri/src/command_tests.rs` sowie tatsächliches HTTP in `ccs-overlay-server/tests/http_contract.rs`. Einstiegspunkt-Tests kompilieren View/Solo und laden HTTP; ihre WebSocket-Transportseite ist kontrolliert. Native IPC prüft einen echten Overlay-WebSocket. OBS/CEF und installierte Pakete bleiben eigene Betriebsabnahme.

Das gemeinsame Canvas-Frontend wird auch vom Rust-Host verwendet. Bei Änderungen am Built-in-Katalog zusätzlich `tauri-app/src-tauri/crates/ccs-overlay-server/src/assets.rs` (`list_widget_types` / `list_shape_types`) synchron halten. Der Katalog muss den im Canvas-Frontend registrierten Built-ins entsprechen.

Vor einem Rust-Test/Build zuerst im `CanvasOverlay` `npm ci` und `npm run build` ausführen. `ccs-overlay-server/build.rs` bettet `editor/`, `view/`, `solo/`, `shared/` einschließlich der generierten Bundles in die Binary ein. Installation benötigt keinen Checkout. `CCS_OVERLAY_ASSETS` ist ausschließlich ein Debug-Override. Bei Änderungen am Buildablauf auch `build/Build-Tauri-Release.ps1` und den Tauri-CI-Job prüfen. Verifikation: `cargo test --workspace` unter `tauri-app/src-tauri`, insbesondere `tests/distribution.rs` und `tests/http_contract.rs`.
