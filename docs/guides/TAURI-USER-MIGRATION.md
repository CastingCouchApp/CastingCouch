# Umstieg von der WPF-App auf CastingCouch 8 (Tauri)

Ab CastingCouch 8 gibt es nur noch die Tauri-App (Windows + macOS). Die frühere WPF-App wird nicht mehr weiterentwickelt und erhält keine Updates mehr.

## Umstieg

1. WPF-App beenden (sie und die Tauri-App würden sonst beide den Overlay-Port 8765 belegen wollen).
2. Tauri-Setup aus dem GitHub-Release installieren: `CastingCouch-<version>-win-x64-setup.exe` (oder `.msi`), auf macOS `CastingCouch-<version>-macos.dmg`.
3. CastingCouch starten. Vorhandene Daten werden ohne Einrichtungsassistent übernommen.
4. Optional: die alte WPF-App deinstallieren. Der Datenordner bleibt dabei erhalten.

Die WPF-App findet kein Update auf Version 8, weil Releases kein `update-manifest.json` für WPF mehr enthalten. Der Umstieg ist deshalb einmalig manuell.

## Daten

Einstellungen, Profile, Overlay-Layouts und Chat-Verlauf bleiben unter:

- Windows: `%LocalAppData%\CreatorControlSuite\`
- macOS: `~/Library/Application Support/CreatorControlSuite/`

Die App liest `settings.json` (Schema 2) ohne Konvertierung. Daten der noch älteren „StreamingSuite“ lassen sich unter Einstellungen → „Datensicherung & Migration“ mit Vorschau übernehmen. OAuth-Tokens liegen im System-Keyring; nach dem Umstieg ist gegebenenfalls ein erneuter Login bei Twitch und Spotify nötig.

## Overlay / OBS

Browserquellen ändern sich nicht:

- `http://127.0.0.1:8765/view/{canvasId}`
- `http://127.0.0.1:8765/w/{widget}`

## Updates

GitHub-Releases enthalten signierte Manifeste (ProductId `CreatorControlSuite`):

- Windows: `update-manifest-tauri-win.json` → NSIS-Setup
- macOS: `update-manifest-tauri-macos.json` → DMG

Der Kanal in `settings.json` bleibt `Alpha`/`Beta`/`Stable`. Die App prüft RSA-Signatur und SHA-256, sichert den Installationsordner nach `Backups/{version}` und startet den Installer.
