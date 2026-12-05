# Tauri-Abnahme (M5) — Checkliste

Ziel: die in der [Feature-Matrix](../architecture/TAURI-FEATURE-PARITY.md) als „Implementiert“ geführten Pakete mit **installierten** Paketen auf Windows und macOS bestätigen. Jede Zeile einmal pro Plattform abhaken; Fehler mit Supportpaket (Diagnose → „Supportpaket erstellen“) melden. Erst danach Abnahme-Checkboxen der Matrix setzen und über den Cutover entscheiden.

**Nutzerentscheidung 5. Dezember 2026:** Die Windows-Abnahme ist vorerst zurückgestellt und blockiert den Abschluss nicht; maßgeblich ist die macOS-Abnahme. Die Spalte „Win“ ist bis auf Weiteres optional.

Vorbereitung: Release-Pakete aus `.github/workflows/release.yml` (NSIS/MSI bzw. DMG) auf einem Rechner ohne Repository. Für Probeläufe ohne echte Daten: `CASTINGCOUCH_DATA_ROOT=<Testordner>` setzen.

| Win | Mac | Schritt | Matrix |
|---|---|---|---|
| [ ] | [x] | Installation, Start ohne Repository; zweite Instanz wird verhindert (macOS: Release-Bundle, [Smoke-Test](../architecture/TAURI-FEATURE-PARITY.md) 5.12.2026) | B2, B5 |
| [ ] | [ ] | Rechtstexte bestätigen, Ersteinrichtung abschließen (bzw. vorhandene WPF-Daten werden ohne Wizard übernommen) | SYS1, SYS2 |
| [ ] | [ ] | Vorhandene WPF-Daten: Einstellungen, Profile, Layouts, Chat-Verlauf sichtbar; Legacy-Import mit Vorschau | B4, SYS3, SYS4 |
| [ ] | [ ] | Backup erstellen, Vorschau prüfen, wiederherstellen | SYS4 |
| [ ] | [ ] | OBS verbinden; Szenen, Quellen, Audio (Gruppen, Schnellpegel, Profile), Profile/Szenensammlungen/Übergänge | OBS1–OBS6 |
| [ ] | [ ] | Browserquelle per Assistent anlegen; Editor, `/view/<canvas>` und Widgets in OBS | O1–O6 |
| [ ] | [ ] | Twitch-Login (OAuth), Chat, EventSub-Ereignisse, Popout-Login bleibt nach Neustart erhalten | TW1–TW3 |
| [ ] | [ ] | Spotify bzw. YouTube Music verbinden; Player, Playlists, Szenenmusik, Ducking | MU1–MU9 |
| [ ] | [ ] | Alerts: Editor (Audioausgang, Vorschau), Test in OBS, echte Ereignisse | AL1–AL3 |
| [ ] | [ ] | Streamstart mit Vorprüfung, Live-Dashboard und TitleBar-Widgets, Streamende/Raid | DA1–DA4 |
| [ ] | [ ] | Dienstabbruch/Portkonflikt während des Streams: Fehler sichtbar, Wiederverbindung | B3, B5 |
| [ ] | [ ] | Autostart an/aus (Neuanmeldung), Schließen in den Infobereich, Wiederherstellen über Symbol/Dock | SYS7 |
| [ ] | [ ] | Diagnose: Readiness, Logs, Spotify-API-Inspektor, Supportpaket | SYS5 |
| [ ] | [ ] | App beenden, neu starten: Daten und Verbindungen bleiben erhalten | B4, B5 |
| [ ] | [ ] | Signiertes Update von Version N auf N+1 installieren; Journal meldet „Update abgeschlossen“ | SYS6 |

Außerhalb der Technik vor Veröffentlichung:

- [ ] EULA und Datenschutzhinweise juristisch prüfen und die Entwurfsversion (`draft-2026-07-13`) ersetzen.
- [ ] Cutover-Entscheidung: WPF-Release einstellen oder parallel weiterführen.
