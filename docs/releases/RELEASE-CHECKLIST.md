# Release-Checkliste

## Build
- [ ] `release.yml` grün: Tauri-Tests und Bundles auf Windows und macOS
- [ ] NSIS-Setup, MSI und DMG mit Version aus `version.json`
- [ ] `update-manifest-tauri-win.json` / `update-manifest-tauri-macos.json` signiert erzeugt

## Sicherheit
- [ ] keine Private Keys im Projekt/Installer
- [ ] `tauri-app/src-tauri/keys/update-public.pem` vorhanden
- [ ] GitHub Secret `UPDATE_SIGNING_KEY_PEM` gesetzt
- [ ] Update-Manifest und Paket geprüft

## Recht
- [ ] Spotify-Nutzungsmodell, Attribution und kommerzielle Freigabe schriftlich geprüft
- [ ] Spotify-Development-/Extended-Quota-Modus und aktuelle API-Grenzen geprüft

## End-to-End
- [ ] OBS/Twitch/Spotify verbunden
- [ ] Chat und Events getestet
- [ ] Alerts getestet
- [ ] Stream Deck, Backup/Restore und Update getestet
- [ ] In-App-Update gegen GitHub Release getestet

## Release
- [ ] GitHub Release enthält NSIS/MSI/DMG und `update-manifest-tauri-*.json`
- [ ] Installation, Upgrade und Deinstallation auf sauberem System getestet (macOS maßgeblich, Windows optional)
