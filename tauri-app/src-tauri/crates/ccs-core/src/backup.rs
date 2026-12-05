//! SYS4: data backups with manifest, preview and restore with safety backup.
//! Archives use the WPF name pattern `Backups/backup-<yyyyMMdd-HHmmss>-<version>.zip`
//! with paths relative to the data root, so C# backups (without manifest) stay restorable.
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const MANIFEST: &str = "backup-manifest.json";
const FORMAT: &str = "CastingCouchBackup";
/// Not data: logs, crash dumps, other backups, downloads, browser profiles and runtime markers.
const EXCLUDED_DIRS: &[&str] = &[
    "Logs",
    "CrashReports",
    "Backups",
    "Downloads",
    "UpdateTransactions",
    "WebView",
];
const EXCLUDED_FILES: &[&str] = &[
    "castingcouch.lock",
    "active-session.json",
    "installation-state.json",
    "settings.json.bak",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ManifestFile {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct BackupManifest {
    pub format: String,
    pub format_version: u32,
    pub created_at: DateTime<Utc>,
    pub app_version: String,
    pub reason: String,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub id: String,
    pub path: String,
    pub created_at: Option<DateTime<Utc>>,
    pub version: String,
    pub reason: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub has_manifest: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntryPreview {
    pub path: String,
    pub size_bytes: u64,
    /// "Neu", "Überschreiben" or "Unverändert".
    pub action: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupPreview {
    pub backup: BackupInfo,
    pub entries: Vec<BackupEntryPreview>,
    /// Current data files that are not in the archive; restore keeps them.
    pub kept: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored: usize,
    pub safety_backup: BackupInfo,
    pub warnings: Vec<String>,
}

pub fn secrets_warning() -> String {
    "Anmeldungen (OAuth-Tokens, Passwörter) liegen im Schlüsselbund des Betriebssystems und sind nicht enthalten; nach einer Wiederherstellung auf einem anderen Rechner erneut anmelden.".into()
}

#[derive(Debug, Clone)]
pub struct BackupService {
    data_root: PathBuf,
    backups: PathBuf,
}

fn io(context: &str, error: impl std::fmt::Display) -> String {
    format!("{context}: {error}")
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Archive entry name → safe relative path (zip-slip and absolute paths rejected).
fn safe_relative(name: &str) -> Option<PathBuf> {
    let normalized = name.replace('\\', "/");
    let path = Path::new(&normalized);
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn rel_string(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

impl BackupService {
    pub fn new(data_root: impl Into<PathBuf>, backups: impl Into<PathBuf>) -> Self {
        Self {
            data_root: data_root.into(),
            backups: backups.into(),
        }
    }

    /// Data files that belong into a backup, sorted, relative with `/`.
    pub fn data_files(&self) -> Result<Vec<String>, String> {
        let mut files = vec![];
        let mut stack = vec![self.data_root.clone()];
        while let Some(dir) = stack.pop() {
            let entries = match std::fs::read_dir(&dir) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(io("Datenordner nicht lesbar", e)),
            };
            for entry in entries {
                let entry = entry.map_err(|e| io("Datenordner nicht lesbar", e))?;
                let path = entry.path();
                let rel = path.strip_prefix(&self.data_root).unwrap().to_path_buf();
                let name = entry.file_name().to_string_lossy().into_owned();
                let file_type = entry.file_type().map_err(|e| io("Datenordner", e))?;
                let top = rel.components().count() == 1;
                if file_type.is_dir() {
                    if top
                        && (EXCLUDED_DIRS.contains(&name.as_str()) || name.starts_with(".restore-"))
                    {
                        continue;
                    }
                    stack.push(path);
                } else if file_type.is_file() {
                    if (top && EXCLUDED_FILES.contains(&name.as_str())) || name.ends_with(".tmp") {
                        continue;
                    }
                    files.push(rel_string(&rel));
                }
            }
        }
        files.sort();
        Ok(files)
    }

    pub fn create(&self, app_version: &str, reason: &str) -> Result<BackupInfo, String> {
        self.create_at(app_version, reason, Local::now())
    }

    fn create_at(
        &self,
        app_version: &str,
        reason: &str,
        now: DateTime<Local>,
    ) -> Result<BackupInfo, String> {
        std::fs::create_dir_all(&self.backups).map_err(|e| io("Backup-Ordner", e))?;
        let version: String = app_version
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let stamp = now.format("%Y%m%d-%H%M%S");
        let mut name = format!("backup-{stamp}-{version}.zip");
        let mut counter = 2;
        while self.backups.join(&name).exists() {
            name = format!("backup-{stamp}-{version}-{counter}.zip");
            counter += 1;
        }
        let target = self.backups.join(&name);
        let tmp = self.backups.join(format!("{name}.tmp"));
        let result = (|| {
            let file = std::fs::File::create(&tmp).map_err(|e| io("Backup", e))?;
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            let mut manifest = BackupManifest {
                format: FORMAT.into(),
                format_version: 1,
                created_at: now.with_timezone(&Utc),
                app_version: app_version.into(),
                reason: reason.into(),
                files: vec![],
            };
            for rel in self.data_files()? {
                let bytes = std::fs::read(self.data_root.join(&rel))
                    .map_err(|e| io(&format!("{rel} nicht lesbar"), e))?;
                zip.start_file(&rel, options).map_err(|e| io("Backup", e))?;
                zip.write_all(&bytes).map_err(|e| io("Backup", e))?;
                manifest.files.push(ManifestFile {
                    path: rel,
                    size_bytes: bytes.len() as u64,
                    sha256: sha256(&bytes),
                });
            }
            zip.start_file(MANIFEST, options)
                .map_err(|e| io("Backup", e))?;
            zip.write_all(&serde_json::to_vec_pretty(&manifest).unwrap())
                .map_err(|e| io("Backup", e))?;
            zip.finish()
                .map_err(|e| io("Backup", e))?
                .sync_all()
                .map_err(|e| io("Backup", e))?;
            std::fs::rename(&tmp, &target).map_err(|e| io("Backup", e))
        })();
        if let Err(error) = result {
            let _ = std::fs::remove_file(&tmp);
            return Err(error);
        }
        self.info(&name)
    }

    fn resolve(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty()
            || id.contains(['/', '\\'])
            || id.contains("..")
            || !id.starts_with("backup-")
            || !id.ends_with(".zip")
        {
            return Err("Ungültige Backup-Auswahl.".into());
        }
        let path = self.backups.join(id);
        path.is_file()
            .then_some(path)
            .ok_or_else(|| format!("Backup „{id}“ existiert nicht mehr."))
    }

    fn open(&self, path: &Path) -> Result<zip::ZipArchive<std::fs::File>, String> {
        let file = std::fs::File::open(path).map_err(|e| io("Backup nicht lesbar", e))?;
        zip::ZipArchive::new(file).map_err(|e| io("Backup ist beschädigt", e))
    }

    fn manifest(
        archive: &mut zip::ZipArchive<std::fs::File>,
    ) -> Result<Option<BackupManifest>, String> {
        let mut entry = match archive.by_name(MANIFEST) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(io("Backup-Manifest", e)),
        };
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .map_err(|e| io("Backup-Manifest", e))?;
        let manifest: BackupManifest =
            serde_json::from_str(&text).map_err(|e| io("Backup-Manifest ist beschädigt", e))?;
        if manifest.format != FORMAT {
            return Err("Unbekanntes Backup-Format.".into());
        }
        Ok(Some(manifest))
    }

    fn info(&self, id: &str) -> Result<BackupInfo, String> {
        let path = self.resolve(id)?;
        let meta = std::fs::metadata(&path).map_err(|e| io("Backup", e))?;
        let mut archive = self.open(&path)?;
        let manifest = Self::manifest(&mut archive)?;
        let file_count = (0..archive.len())
            .filter(|&i| {
                archive
                    .by_index(i)
                    .map(|e| e.is_file() && e.name() != MANIFEST)
                    .unwrap_or(false)
            })
            .count();
        // C# names: backup-<yyyyMMdd>-<HHmmss>-<version>.zip
        let legacy_version = id
            .trim_end_matches(".zip")
            .splitn(4, '-')
            .nth(3)
            .unwrap_or("unbekannt")
            .to_owned();
        Ok(BackupInfo {
            id: id.into(),
            path: path.display().to_string(),
            created_at: manifest
                .as_ref()
                .map(|m| m.created_at)
                .or_else(|| meta.modified().ok().map(DateTime::<Utc>::from)),
            version: manifest
                .as_ref()
                .map(|m| m.app_version.clone())
                .unwrap_or(legacy_version),
            reason: manifest
                .as_ref()
                .map(|m| m.reason.clone())
                .unwrap_or_else(|| "WPF-Backup".into()),
            size_bytes: meta.len(),
            file_count,
            has_manifest: manifest.is_some(),
        })
    }

    pub fn list(&self) -> Result<Vec<BackupInfo>, String> {
        let entries = match std::fs::read_dir(&self.backups) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(io("Backup-Ordner nicht lesbar", e)),
        };
        let mut list = vec![];
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("backup-") && name.ends_with(".zip") && entry.path().is_file() {
                // A damaged archive stays visible instead of hiding all other backups.
                list.push(self.info(&name).unwrap_or_else(|error| BackupInfo {
                    id: name.clone(),
                    path: entry.path().display().to_string(),
                    created_at: None,
                    version: "unbekannt".into(),
                    reason: format!("Nicht lesbar: {error}"),
                    size_bytes: entry.metadata().map(|m| m.len()).unwrap_or_default(),
                    file_count: 0,
                    has_manifest: false,
                }));
            }
        }
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
        Ok(list)
    }

    /// Reads and verifies all entries; returns relative path → bytes.
    fn read_verified(&self, id: &str) -> Result<(BackupInfo, BTreeMap<String, Vec<u8>>), String> {
        let info = self.info(id)?;
        let mut archive = self.open(&self.resolve(id)?)?;
        let manifest = Self::manifest(&mut archive)?;
        let mut files = BTreeMap::new();
        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| io("Backup ist beschädigt", e))?;
            if !entry.is_file() || entry.name() == MANIFEST {
                continue;
            }
            let rel = safe_relative(entry.name())
                .ok_or_else(|| format!("Unsicherer Pfad im Backup: {}", entry.name()))?;
            let mut bytes = vec![];
            entry
                .read_to_end(&mut bytes)
                .map_err(|e| io("Backup ist beschädigt", e))?;
            files.insert(rel_string(&rel), bytes);
        }
        if let Some(manifest) = manifest {
            for file in &manifest.files {
                let bytes = files
                    .get(&file.path)
                    .ok_or_else(|| format!("Backup unvollständig: {} fehlt.", file.path))?;
                if sha256(bytes) != file.sha256 {
                    return Err(format!("Prüfsumme stimmt nicht: {}", file.path));
                }
            }
        }
        Ok((info, files))
    }

    pub fn preview(&self, id: &str) -> Result<BackupPreview, String> {
        let (backup, files) = self.read_verified(id)?;
        let mut warnings = vec![secrets_warning()];
        if !backup.has_manifest {
            warnings.push(
                "WPF-Backup ohne Manifest: Inhalt kann nicht auf Vollständigkeit geprüft werden."
                    .into(),
            );
        }
        let entries = files
            .iter()
            .map(|(rel, bytes)| BackupEntryPreview {
                path: rel.clone(),
                size_bytes: bytes.len() as u64,
                action: match std::fs::read(self.data_root.join(rel)) {
                    Ok(current) if current == *bytes => "Unverändert",
                    Ok(_) => "Überschreiben",
                    Err(_) => "Neu",
                }
                .into(),
            })
            .collect();
        let kept = self
            .data_files()?
            .into_iter()
            .filter(|rel| !files.contains_key(rel))
            .collect();
        Ok(BackupPreview {
            backup,
            entries,
            kept,
            warnings,
        })
    }

    /// Verifies the archive, saves the current data, then writes every file atomically.
    pub fn restore(&self, id: &str, app_version: &str) -> Result<RestoreResult, String> {
        let (_, files) = self.read_verified(id)?;
        let safety_backup = self
            .create(app_version, "Vor Wiederherstellung")
            .map_err(|e| format!("Sicherheitskopie fehlgeschlagen, nichts geändert: {e}"))?;
        let mut restored = 0;
        for (rel, bytes) in &files {
            let target = self.data_root.join(rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| io(rel, e))?;
            }
            let tmp = PathBuf::from(format!(
                "{}.{}.tmp",
                target.display(),
                uuid::Uuid::new_v4().simple()
            ));
            std::fs::write(&tmp, bytes)
                .and_then(|_| std::fs::rename(&tmp, &target))
                .map_err(|e| {
                    let _ = std::fs::remove_file(&tmp);
                    format!(
                        "{rel} konnte nicht wiederhergestellt werden ({e}). Sicherheitskopie: {}",
                        safety_backup.id
                    )
                })?;
            restored += 1;
        }
        Ok(RestoreResult {
            restored,
            safety_backup,
            warnings: vec![secrets_warning()],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(root: &Path) {
        std::fs::create_dir_all(root.join("Profiles")).unwrap();
        std::fs::create_dir_all(root.join("Overlay/layouts")).unwrap();
        std::fs::create_dir_all(root.join("Logs")).unwrap();
        std::fs::write(root.join("settings.json"), r#"{"SchemaVersion":2}"#).unwrap();
        std::fs::write(root.join("Profiles/a.json"), "profile").unwrap();
        std::fs::write(root.join("Overlay/layouts/default.json"), "layout").unwrap();
        std::fs::write(root.join("Logs/suite.jsonl"), "log").unwrap();
        std::fs::write(root.join("castingcouch.lock"), "").unwrap();
        std::fs::write(root.join("installation-state.json"), "{}").unwrap();
    }

    #[test]
    fn backup_contains_data_with_manifest_and_restores_after_safety_backup() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("CreatorControlSuite");
        seed(&root);
        let service = BackupService::new(&root, root.join("Backups"));
        let now = Local::now();
        let backup = service.create_at("8.0.0-beta.1", "Manuell", now).unwrap();
        assert!(backup.id.starts_with(&format!(
            "backup-{}-8.0.0-beta.1",
            now.format("%Y%m%d-%H%M%S")
        )));
        assert!(backup.has_manifest);
        assert_eq!(backup.file_count, 3);
        assert_eq!(backup.reason, "Manuell");
        let second = service.create_at("8.0.0-beta.1", "Manuell", now).unwrap();
        assert_ne!(second.id, backup.id);

        std::fs::write(
            root.join("settings.json"),
            r#"{"SchemaVersion":2,"changed":true}"#,
        )
        .unwrap();
        std::fs::remove_file(root.join("Profiles/a.json")).unwrap();
        std::fs::write(root.join("notifications.json"), "[]").unwrap();
        let preview = service.preview(&backup.id).unwrap();
        let action = |p: &str| {
            preview
                .entries
                .iter()
                .find(|e| e.path == p)
                .unwrap()
                .action
                .clone()
        };
        assert_eq!(action("settings.json"), "Überschreiben");
        assert_eq!(action("Profiles/a.json"), "Neu");
        assert_eq!(action("Overlay/layouts/default.json"), "Unverändert");
        assert_eq!(preview.kept, vec!["notifications.json"]);
        assert!(preview.warnings[0].contains("Schlüsselbund"));

        let result = service.restore(&backup.id, "8.0.0-beta.1").unwrap();
        assert_eq!(result.restored, 3);
        assert_eq!(
            std::fs::read_to_string(root.join("settings.json")).unwrap(),
            r#"{"SchemaVersion":2}"#
        );
        assert_eq!(
            std::fs::read_to_string(root.join("Profiles/a.json")).unwrap(),
            "profile"
        );
        assert!(root.join("notifications.json").exists());
        assert_eq!(result.safety_backup.reason, "Vor Wiederherstellung");
        let safety = service.preview(&result.safety_backup.id).unwrap();
        assert!(safety
            .entries
            .iter()
            .any(|e| e.path == "notifications.json"));
        assert_eq!(service.list().unwrap().len(), 3);
    }

    #[test]
    fn csharp_backups_restore_and_corrupt_or_unsafe_archives_change_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        seed(&root);
        std::fs::create_dir_all(root.join("Backups")).unwrap();
        let write_zip = |name: &str, entries: &[(&str, &str)]| {
            let file = std::fs::File::create(root.join("Backups").join(name)).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            for (path, text) in entries {
                zip.start_file(*path, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        };
        write_zip(
            "backup-20260801-101500-7.9.0.zip",
            &[
                ("settings.json", "wpf"),
                ("Secrets\\twitch.secret", "dpapi"),
            ],
        );
        let service = BackupService::new(&root, root.join("Backups"));
        let info = &service.list().unwrap()[0];
        assert_eq!(info.version, "7.9.0");
        assert_eq!(info.reason, "WPF-Backup");
        assert!(!info.has_manifest);
        let preview = service.preview(&info.id).unwrap();
        assert!(preview
            .entries
            .iter()
            .any(|e| e.path == "Secrets/twitch.secret"));
        assert!(preview.warnings.iter().any(|w| w.contains("ohne Manifest")));
        service.restore(&info.id, "8.0.0").unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("settings.json")).unwrap(),
            "wpf"
        );

        write_zip(
            "backup-20260802-101500-evil.zip",
            &[("../escape.txt", "x"), ("settings.json", "evil")],
        );
        let error = service
            .restore("backup-20260802-101500-evil.zip", "8.0.0")
            .unwrap_err();
        assert!(error.contains("Unsicherer Pfad"));
        assert!(!dir.path().parent().unwrap().join("escape.txt").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("settings.json")).unwrap(),
            "wpf"
        );

        let good = service.create("8.0.0", "Manuell").unwrap();
        // Tamper with a file but keep the original manifest.
        let path = root.join("Backups").join(&good.id);
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut manifest = String::new();
        archive
            .by_name(MANIFEST)
            .unwrap()
            .read_to_string(&mut manifest)
            .unwrap();
        drop(archive);
        write_zip(
            &good.id,
            &[("settings.json", "tampered"), (MANIFEST, &manifest)],
        );
        let error = service.preview(&good.id).unwrap_err();
        assert!(
            error.contains("unvollständig") || error.contains("Prüfsumme"),
            "{error}"
        );
        std::fs::write(
            root.join("Backups/backup-20260803-000000-x.zip"),
            "not a zip",
        )
        .unwrap();
        assert!(service
            .list()
            .unwrap()
            .iter()
            .any(|b| b.reason.starts_with("Nicht lesbar")));
        assert!(service.preview("../settings.json").is_err());
        assert!(service.restore("backup-missing.zip", "8.0.0").is_err());
    }
}
