# Signierte Updates

RSA-SHA256-Prüfung für Update-Manifeste sowie SHA-256- und Größenprüfung für Pakete.

## ProductId und Kanäle

**ProductId ist immer `CreatorControlSuite`** (unverändert seit der WPF-App, gleicher RSA-Public-Key).

Der Settings-Kanal `Alpha` / `Beta` / `Stable` kommt aus der Versionsnummer (`0.2.0-beta.1` → Beta, `0.1.0` → Stable) und liegt in `settings.json`.

| Plattform | Manifest-Asset | Paket |
|--------|----------------|-------|
| Windows | `update-manifest-tauri-win.json` | `CastingCouch-{version}-win-x64-setup.exe` (NSIS; MSI zusätzlich im Release) |
| macOS | `update-manifest-tauri-macos.json` | `CastingCouch-{version}-macos.dmg` |

Seit dem Cutover (5. Dezember 2026) enthalten Releases kein WPF-`update-manifest.json` mehr; WPF-Installationen steigen einmalig manuell um ([User-Guide](../guides/TAURI-USER-MIGRATION.md)).

## Artefakte pro Release

GitHub Release (`CastingCouchApp/CastingCouch`) enthält:

- `CastingCouch-{version}-win-x64-setup.exe` – NSIS (currentUser)
- `CastingCouch-{version}-win-x64.msi` – MSI
- `CastingCouch-{version}-macos.dmg` – macOS (ohne Apple-Notarize)
- `update-manifest-tauri-win.json` / `update-manifest-tauri-macos.json` – signierte Manifeste

## Signierung

1. Public Key liegt unter `tauri-app/src-tauri/keys/update-public.pem` und wird in `ccs-core` eingebettet.
2. Private Key nur als GitHub-Secret `UPDATE_SIGNING_KEY_PEM` oder lokal unter `tools/dev-keys/update-private.pem`.
3. Kanonische Payload (UTF-8, `\n`-Zeilen):

```
ProductId
Version
Channel
PackageFileName
PackageSha256
PackageSizeBytes
PublishedAt (ISO-8601 "o", UTC)
MinimumVersion
ReleaseNotes (CRLF → LF)
```

Signatur: RSA-SHA256, PKCS#1, Base64 im Feld `Signature`.

Lokal erzeugen:

```powershell
./build/New-UpdateArtifacts.ps1 `
  -PackageZipPath artifacts/tauri/CastingCouch-VERSION-win-x64-setup.exe `
  -Version VERSION `
  -ManifestFileName update-manifest-tauri-win.json `
  -PrivateKeyPath tools/dev-keys/update-private.pem
```

Smoke-Test: `./build/Test-UpdateManifest.ps1`.

Schlüssel neu erzeugen: `./tools/Generate-DevelopmentKeys.ps1` (kopiert den Public Key nach `tauri-app/src-tauri/keys/`).
