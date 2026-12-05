//! SYS4: import from the former "StreamingSuite" (C# `LegacyMigrationService`),
//! extended by a field-level preview before anything is written.
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LegacyCandidate {
    pub source_path: String,
    pub display_name: String,
    pub detected_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LegacyChange {
    pub field: String,
    pub current: Value,
    pub imported: Value,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LegacyImportPlan {
    pub source_path: String,
    pub imported_items: Vec<String>,
    pub changes: Vec<LegacyChange>,
    pub warnings: Vec<String>,
    #[serde(skip)]
    pub settings: Value,
}

/// Same three locations as C#: Documents, LocalAppData and AppData (roaming).
pub fn default_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = [
        dirs::document_dir(),
        dirs::data_local_dir(),
        dirs::data_dir(),
    ]
    .into_iter()
    .flatten()
    .map(|dir| dir.join("StreamingSuite"))
    .collect();
    roots.dedup();
    roots
}

pub fn detect(roots: &[PathBuf]) -> Vec<LegacyCandidate> {
    roots
        .iter()
        .filter(|root| root.is_dir())
        .map(|root| {
            let mut items = vec![];
            for (path, dir, label) in [
                ("settings.json", false, "Einstellungen"),
                ("overlay-data.json", false, "Overlay-Daten"),
                ("content", true, "Overlay-Inhalte"),
                ("alerts", true, "Alert-Dateien"),
            ] {
                let target = root.join(path);
                if (dir && target.is_dir()) || (!dir && target.is_file()) {
                    items.push(label.to_owned());
                }
            }
            LegacyCandidate {
                source_path: root.display().to_string(),
                display_name: "Bisherige Streaming Suite".into(),
                detected_items: items,
            }
        })
        .collect()
}

/// Builds the import without writing it; `settings` is the current settings value.
pub fn plan(source: &Path, settings: &Value) -> Result<LegacyImportPlan, String> {
    if !source.is_dir() {
        return Err(format!("Ordner nicht gefunden: {}", source.display()));
    }
    let mut next = settings.clone();
    let mut changes = vec![];
    let mut imported = vec![];
    let mut warnings = vec![];
    let mut set = |next: &mut Value, section: &str, key: &str, value: Value| {
        if !next[section].is_object() {
            next[section] = json!({});
        }
        let current = next[section][key].clone();
        if current != value {
            changes.push(LegacyChange {
                field: format!("{section}.{key}"),
                current,
                imported: value.clone(),
            });
        }
        next[section][key] = value;
    };
    let legacy_settings = source.join("settings.json");
    if legacy_settings.is_file() {
        match std::fs::read(&legacy_settings)
            .map_err(|e| e.to_string())
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).map_err(|e| e.to_string()))
        {
            Ok(root) => {
                let text = |key: &str| root[key].as_str().map(str::to_owned);
                let int = |key: &str| root[key].as_i64();
                if let Some(v) = text("obsHost") {
                    set(&mut next, "Obs", "Host", json!(v));
                }
                if let Some(v) = int("obsPort") {
                    set(&mut next, "Obs", "Port", json!(v));
                }
                if let Some(v) = text("twitchChannel") {
                    set(&mut next, "Twitch", "ChannelName", json!(v));
                    set(&mut next, "Branding", "ChannelName", json!(v));
                }
                if let Some(v) = text("overlayRoot") {
                    set(&mut next, "Overlay", "RootPath", json!(v));
                }
                for (key, field) in [
                    ("startScene", "StartScene"),
                    ("liveScene", "LiveScene"),
                    ("pauseScene", "PauseScene"),
                    ("endScene", "EndScene"),
                ] {
                    if let Some(v) = text(key) {
                        set(&mut next, "Obs", field, json!(v));
                    }
                }
                if let Some(v) = int("endSceneSeconds") {
                    set(&mut next, "Workflow", "EndSceneSeconds", json!(v));
                }
                imported.push("Einstellungen".to_owned());
            }
            Err(error) => warnings.push(format!(
                "Legacy-Einstellungen konnten nicht vollständig gelesen werden: {error}"
            )),
        }
    }
    let content = source.join("content");
    if content.is_dir() {
        set(
            &mut next,
            "Overlay",
            "RootPath",
            json!(content.display().to_string()),
        );
        imported.push("Overlay-Pfad".into());
    }
    if source.join("alerts").is_dir() {
        imported.push("Alert-Dateien erkannt".into());
        warnings.push(
            "Alert-Dateien wurden erkannt. Die Zuordnung zu Alert-Typen muss einmalig geprüft werden."
                .into(),
        );
    }
    Ok(LegacyImportPlan {
        source_path: source.display().to_string(),
        imported_items: imported,
        changes,
        warnings,
        settings: next,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_items_and_plans_csharp_field_mapping_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("StreamingSuite");
        std::fs::create_dir_all(legacy.join("content")).unwrap();
        std::fs::create_dir_all(legacy.join("alerts")).unwrap();
        std::fs::write(
            legacy.join("settings.json"),
            r#"{"obsHost":"10.0.0.2","obsPort":4460,"twitchChannel":"couch","startScene":"Intro","endSceneSeconds":45}"#,
        )
        .unwrap();
        let found = detect(&[legacy.clone(), dir.path().join("missing")]);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].detected_items,
            vec!["Einstellungen", "Overlay-Inhalte", "Alert-Dateien"]
        );
        let settings = json!({"Obs":{"Host":"127.0.0.1","Port":4455,"StartScene":"Start","Password":"keep"},"Twitch":{"ChannelName":""}});
        let plan = plan(&legacy, &settings).unwrap();
        assert_eq!(
            plan.imported_items,
            vec!["Einstellungen", "Overlay-Pfad", "Alert-Dateien erkannt"]
        );
        let fields: Vec<_> = plan.changes.iter().map(|c| c.field.as_str()).collect();
        assert_eq!(
            fields,
            vec![
                "Obs.Host",
                "Obs.Port",
                "Twitch.ChannelName",
                "Branding.ChannelName",
                "Obs.StartScene",
                "Workflow.EndSceneSeconds",
                "Overlay.RootPath"
            ]
        );
        assert_eq!(plan.changes[0].current, json!("127.0.0.1"));
        assert_eq!(plan.settings["Obs"]["Password"], "keep");
        assert_eq!(plan.settings["Twitch"]["ChannelName"], "couch");
        assert_eq!(plan.warnings.len(), 1);
        assert_eq!(settings["Obs"]["Host"], "127.0.0.1");
        std::fs::write(legacy.join("settings.json"), "{").unwrap();
        let broken = super::plan(&legacy, &settings).unwrap();
        assert!(broken.warnings[0].contains("nicht vollständig gelesen"));
        assert!(super::plan(&dir.path().join("none"), &settings).is_err());
    }
}
