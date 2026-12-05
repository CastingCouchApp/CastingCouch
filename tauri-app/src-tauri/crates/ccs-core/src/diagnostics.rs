//! SYS5: readiness checks (C# Release-Check / Installer-Selbsttest / Beta-Readiness)
//! and the redacted support package (`.ccssupport` ZIP of `SupportPackageService`).
use crate::logging::LogEntry;
use crate::redact::redact;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessCheck {
    pub area: String,
    /// "OK", "Warnung" or "Fehler".
    pub status: String,
    pub detail: String,
    pub blocking: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Readiness {
    pub checks: Vec<ReadinessCheck>,
    pub score: u32,
    pub ready: bool,
    pub summary: String,
}

/// Facts collected by the host; kept plain so the evaluation is testable.
#[derive(Debug, Clone, Default)]
pub struct ReadinessFacts {
    pub settings_error: Option<String>,
    pub consent_required: bool,
    pub legal_drafts: bool,
    pub first_run_required: bool,
    pub data_root_error: Option<String>,
    pub log_error: Option<String>,
    pub overlay_error: Option<String>,
    pub update_key_valid: bool,
    pub recent_crash_reports: usize,
}

fn check(area: &str, ok: bool, warn: bool, detail: String, blocking: bool) -> ReadinessCheck {
    ReadinessCheck {
        area: area.into(),
        status: if ok {
            "OK"
        } else if warn {
            "Warnung"
        } else {
            "Fehler"
        }
        .into(),
        detail,
        blocking: !ok && blocking,
    }
}

pub fn evaluate(facts: &ReadinessFacts) -> Readiness {
    let checks = vec![
        check(
            "Konfiguration",
            facts.settings_error.is_none(),
            false,
            facts
                .settings_error
                .clone()
                .unwrap_or_else(|| "settings.json ist gültig.".into()),
            true,
        ),
        check(
            "Rechtliche Bestätigung",
            !facts.consent_required,
            true,
            if facts.consent_required {
                "Offen"
            } else {
                "Bestätigt"
            }
            .into(),
            true,
        ),
        check(
            "Rechtstexte",
            !facts.legal_drafts,
            true,
            if facts.legal_drafts {
                "Entwurf – vor Veröffentlichung juristisch prüfen."
            } else {
                "Final"
            }
            .into(),
            true,
        ),
        check(
            "Ersteinrichtung",
            !facts.first_run_required,
            true,
            if facts.first_run_required {
                "Offen"
            } else {
                "Abgeschlossen"
            }
            .into(),
            false,
        ),
        check(
            "Datenordner",
            facts.data_root_error.is_none(),
            false,
            facts
                .data_root_error
                .clone()
                .unwrap_or_else(|| "Beschreibbar".into()),
            true,
        ),
        check(
            "Protokolle",
            facts.log_error.is_none(),
            true,
            facts
                .log_error
                .clone()
                .unwrap_or_else(|| "Logdatei wird geschrieben.".into()),
            false,
        ),
        check(
            "Overlay-Server",
            facts.overlay_error.is_none(),
            false,
            facts
                .overlay_error
                .clone()
                .unwrap_or_else(|| "Läuft".into()),
            true,
        ),
        check(
            "Update Public Key",
            facts.update_key_valid,
            false,
            if facts.update_key_valid {
                "Vorhanden"
            } else {
                "Ungültig oder fehlt"
            }
            .into(),
            true,
        ),
        check(
            "Crashberichte",
            facts.recent_crash_reports == 0,
            true,
            format!("{} in den letzten 7 Tagen", facts.recent_crash_reports),
            false,
        ),
    ];
    let points: u32 = checks
        .iter()
        .map(|c| match c.status.as_str() {
            "OK" => 100,
            "Warnung" => 60,
            _ => 0,
        })
        .sum();
    let score = points / checks.len() as u32;
    let ready = score >= 85 && !checks.iter().any(|c| c.blocking);
    Readiness {
        summary: if ready {
            "Keine technischen Blocker erkannt.".into()
        } else {
            format!(
                "{} Blocker · Gesamtscore: {score}",
                checks.iter().filter(|c| c.blocking).count()
            )
        },
        checks,
        score,
        ready,
    }
}

/// Resident memory of this process in MB (C# "Arbeitsspeicher der Suite").
pub fn process_memory_mb() -> Option<u64> {
    let pid = sysinfo::get_current_pid().ok()?;
    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map(|p| p.memory() / 1024 / 1024)
}

/// Write probe like the C# installer self-test.
pub fn probe_writable(dir: &Path) -> Option<String> {
    let probe = dir.join(format!(".write-probe-{}", uuid::Uuid::new_v4().simple()));
    match std::fs::write(&probe, b"ok").and_then(|_| std::fs::remove_file(&probe)) {
        Ok(()) => None,
        Err(error) => Some(format!("Nicht beschreibbar: {error}")),
    }
}

pub fn recent_crash_reports(dir: &Path, days: i64) -> usize {
    let limit = std::time::SystemTime::now() - std::time::Duration::from_secs(days as u64 * 86_400);
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("crash-"))
                .filter(|e| {
                    e.metadata()
                        .and_then(|m| m.modified())
                        .is_ok_and(|t| t >= limit)
                })
                .count()
        })
        .unwrap_or_default()
}

/// Whitelist of `SupportPackageService`: no OAuth data, client ids or passwords.
pub fn sanitized_settings(settings: &Value) -> Value {
    let mut out = Map::new();
    for section in [
        "Product",
        "Branding",
        "Obs",
        "Alerts",
        "Overlay",
        "StreamDeck",
        "Updates",
    ] {
        if let Some(value) = settings.get(section) {
            out.insert(section.into(), value.clone());
        }
    }
    if let Some(obs) = out.get_mut("Obs").and_then(Value::as_object_mut) {
        obs.retain(|key, _| !crate::redact::is_sensitive_key(key));
    }
    let pick = |section: &str, keys: &[&str]| {
        let source = &settings[section];
        Value::Object(
            keys.iter()
                .filter_map(|k| source.get(*k).map(|v| ((*k).to_owned(), v.clone())))
                .collect(),
        )
    };
    out.insert(
        "Twitch".into(),
        pick(
            "Twitch",
            &["ChannelName", "AutoConnect", "EnableChat", "EnableEventSub"],
        ),
    );
    out.insert(
        "Spotify".into(),
        pick(
            "Spotify",
            &[
                "AutoConnect",
                "RedirectUri",
                "PreferredDeviceId",
                "StartPlaylistUri",
                "StartVolumePercent",
            ],
        ),
    );
    Value::Object(out)
}

pub struct SupportInput<'a> {
    pub settings: &'a Value,
    pub logs: &'a [LogEntry],
    pub runtime: Value,
    pub readiness: &'a Readiness,
    pub data_root: &'a Path,
    pub crash_reports: &'a Path,
}

fn is_text(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("json" | "jsonl" | "txt" | "log")
    )
}

/// Builds the support ZIP; returns warnings for skipped files.
pub fn write_support_package(target: &Path, input: &SupportInput) -> Result<Vec<String>, String> {
    let mut warnings = vec![];
    let tmp = target.with_extension("ccssupport.tmp");
    let result = (|| {
        let file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let put = |zip: &mut zip::ZipWriter<std::fs::File>, name: &str, bytes: &[u8]| {
            zip.start_file(name, options)
                .and_then(|_| zip.write_all(bytes).map_err(Into::into))
                .map_err(|e| e.to_string())
        };
        put(
            &mut zip,
            "settings-sanitized.json",
            &serde_json::to_vec_pretty(&sanitized_settings(input.settings)).unwrap(),
        )?;
        let logs: Vec<String> = input.logs.iter().rev().map(LogEntry::to_text).collect();
        put(&mut zip, "logs.txt", redact(&logs.join("\n")).as_bytes())?;
        put(
            &mut zip,
            "runtime-health.json",
            &serde_json::to_vec_pretty(
                &json!({"runtime":input.runtime,"readiness":input.readiness}),
            )
            .unwrap(),
        )?;
        for (folder, dir) in [
            ("CrashReports", input.crash_reports.to_path_buf()),
            ("Profiles", input.data_root.join("Profiles")),
        ] {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten().filter(|e| e.path().is_file()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !is_text(&entry.path()) {
                    warnings.push(format!("{folder}/{name} übersprungen (kein Textformat)."));
                    continue;
                }
                match std::fs::read_to_string(entry.path()) {
                    Ok(text) => put(
                        &mut zip,
                        &format!("{folder}/{name}"),
                        redact(&text).as_bytes(),
                    )?,
                    Err(error) => warnings.push(format!("{folder}/{name} nicht lesbar: {error}")),
                }
            }
        }
        let overlay = input.data_root.join("data/overlay-data.json");
        if let Ok(text) = std::fs::read_to_string(&overlay) {
            put(
                &mut zip,
                "Overlay/overlay-data.json",
                redact(&text).as_bytes(),
            )?;
        }
        put(
            &mut zip,
            "support-package-info.txt",
            "CastingCouch Supportpaket\nOAuth-Tokens und Schlüsselbund-Secrets werden nicht exportiert. Einstellungen sind auf eine Positivliste reduziert, Logs und Textdateien geschwärzt.\n".as_bytes(),
        )?;
        zip.finish().map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, target).map_err(|e| e.to_string())
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "Supportpaket konnte nicht erstellt werden: {error}"
        ));
    }
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn readiness_scores_like_csharp_beta_readiness() {
        let good = ReadinessFacts {
            update_key_valid: true,
            ..Default::default()
        };
        let result = evaluate(&good);
        assert!(result.ready);
        assert_eq!(result.score, 100);
        let drafts = evaluate(&ReadinessFacts {
            legal_drafts: true,
            ..good.clone()
        });
        assert!(!drafts.ready);
        let row = drafts
            .checks
            .iter()
            .find(|c| c.area == "Rechtstexte")
            .unwrap();
        assert_eq!((row.status.as_str(), row.blocking), ("Warnung", true));
        let warn_only = evaluate(&ReadinessFacts {
            recent_crash_reports: 2,
            ..good.clone()
        });
        assert!(warn_only.ready);
        assert_eq!(warn_only.score, (8 * 100 + 60) / 9);
        let broken = evaluate(&ReadinessFacts {
            overlay_error: Some("Port belegt".into()),
            ..good
        });
        assert!(broken.summary.starts_with("1 Blocker"));
    }

    #[test]
    fn support_package_uses_whitelist_and_redacts_text() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("Profiles")).unwrap();
        std::fs::create_dir_all(root.join("CrashReports")).unwrap();
        std::fs::write(root.join("Profiles/p.json"), r#"{"refreshToken":"abc"}"#).unwrap();
        std::fs::write(root.join("Profiles/logo.png"), [0u8, 1]).unwrap();
        std::fs::write(root.join("CrashReports/crash-1.json"), "token=zzz").unwrap();
        let settings = json!({
            "Obs":{"Host":"h","Password":"pw"},
            "Twitch":{"ChannelName":"c","ClientId":"id","AccessToken":"t"},
            "Spotify":{"ClientId":"x","AutoConnect":true},
            "Workflow":{"Secret":"w"}
        });
        let readiness = evaluate(&ReadinessFacts::default());
        let target = root.join("support.ccssupport");
        let warnings = write_support_package(
            &target,
            &SupportInput {
                settings: &settings,
                logs: &[],
                runtime: json!({"version":"8"}),
                readiness: &readiness,
                data_root: root,
                crash_reports: &root.join("CrashReports"),
            },
        )
        .unwrap();
        assert_eq!(
            warnings,
            vec!["Profiles/logo.png übersprungen (kein Textformat)."]
        );
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&target).unwrap()).unwrap();
        let mut read = |name: &str| {
            let mut text = String::new();
            zip.by_name(name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            text
        };
        let sanitized: Value = serde_json::from_str(&read("settings-sanitized.json")).unwrap();
        assert_eq!(sanitized["Obs"], json!({"Host":"h"}));
        assert_eq!(sanitized["Twitch"], json!({"ChannelName":"c"}));
        assert_eq!(sanitized["Spotify"], json!({"AutoConnect":true}));
        assert!(sanitized.get("Workflow").is_none());
        assert!(read("Profiles/p.json").contains("[REDACTED]"));
        assert_eq!(read("CrashReports/crash-1.json"), "token=[REDACTED]");
        assert!(read("support-package-info.txt").contains("nicht exportiert"));
        assert!(probe_writable(root).is_none());
        assert_eq!(recent_crash_reports(&root.join("CrashReports"), 7), 1);
    }
}
