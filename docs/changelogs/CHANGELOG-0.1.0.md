# CastingCouch 0.1.0

Erste Version der neuen Versionsreihe: CastingCouch ist jetzt ausschließlich die Tauri-App für Windows und macOS. Die frühere WPF/.NET-App ist eingestellt.

## Umstieg

- Bestehende Daten (Einstellungen, Profile, Overlay-Layouts, Chat-Verlauf) werden aus dem bisherigen Datenordner übernommen.
- WPF-Installationen und Testversionen 8.0.0-beta.x erhalten dieses Release nicht automatisch; einmalig das Setup bzw. DMG installieren. Anleitung: `docs/guides/TAURI-USER-MIGRATION.md`.
- Browserquellen in OBS (`http://127.0.0.1:8765/...`) bleiben unverändert.

## Neu und geändert

- Autostart, Schließen in den Infobereich und Widgets in der Titelleiste; Alert-Editor mit Audioausgang und Vorschau.
- Isolierter Testbetrieb über `CASTINGCOUCH_DATA_ROOT`.
- Keine Rechtstexte, kein Zustimmungsdialog und keine Lizenzierung mehr.
- Chat-Overlay rendert Nachrichten ohne HTML-Strings und lädt Bilder nur über http(s).
- Abhängigkeiten mit Sicherheitsupdates aktualisiert.

## Updates

- Signierte Manifeste `update-manifest-tauri-win.json` und `update-manifest-tauri-macos.json`; Kanal Stable.
