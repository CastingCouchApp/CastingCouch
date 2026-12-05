//! OBS audio group actions and audio profiles (C# Services → OBS mixer).
use super::{queries::classify_input, ObsClient};
use crate::{ModuleError, ModuleResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const MIN_DB: f64 = -100.0;
const MAX_DB: f64 = 26.0;
const MIN_SYNC_MS: i64 = -950;
const MAX_SYNC_MS: i64 = 20_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ObsAudioAction {
    MuteAll { muted: bool },
    SoloCategory { category: String },
    MuteCategory { category: String, muted: bool },
    SetCategoryVolume { category: String, volume_db: f64 },
}

/// One input of a C# `ObsAudioProfileSettings` (settings.json PascalCase).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct AudioProfileEntry {
    pub input_name: String,
    #[serde(default)]
    pub volume_db: f64,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "monitor_none")]
    pub monitor_type: String,
    #[serde(default)]
    pub sync_offset_milliseconds: i64,
}

fn monitor_none() -> String {
    "OBS_MONITORING_TYPE_NONE".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioBatchResult {
    pub applied: u32,
    pub failed: Vec<String>,
    pub message: String,
}

fn valid_category(category: &str) -> ModuleResult<()> {
    match category {
        "microphone" | "game" | "music" | "browser" => Ok(()),
        _ => Err(ModuleError::Message(format!(
            "Unbekannte Audiogruppe „{category}“"
        ))),
    }
}

fn with_failures(message: String, failed: &[String]) -> String {
    if failed.is_empty() {
        message
    } else {
        format!("{message} Fehlgeschlagen: {}.", failed.join(", "))
    }
}

impl ObsClient {
    /// Current inputs with their C# audio category, in OBS order.
    async fn categorized_inputs(&self) -> ModuleResult<Vec<(String, &'static str)>> {
        let list = self.send_request("GetInputList", None).await?;
        let entries = list["inputs"]
            .as_array()
            .ok_or_else(|| ModuleError::Message("Ungültige OBS-Quellenliste".into()))?;
        Ok(entries
            .iter()
            .filter_map(|entry| {
                let name = entry["inputName"].as_str()?.trim();
                (!name.is_empty()).then(|| {
                    (
                        name.to_owned(),
                        classify_input(
                            name,
                            entry["inputKind"].as_str().unwrap_or_default(),
                            entry["unversionedInputKind"].as_str().unwrap_or_default(),
                        ),
                    )
                })
            })
            .collect())
    }

    pub async fn audio_action(&self, action: ObsAudioAction) -> ModuleResult<AudioBatchResult> {
        let inputs = self.categorized_inputs().await?;
        let mut applied = 0;
        let mut failed = Vec::new();
        let mut run = |ok: bool, name: &str| {
            if ok {
                applied += 1
            } else {
                failed.push(name.to_owned())
            }
        };
        let message = match &action {
            ObsAudioAction::MuteAll { muted } => {
                for (name, _) in &inputs {
                    run(self.set_mute(name, *muted).await, name);
                }
                format!(
                    "Alle Audioquellen: {applied} Quellen {}.",
                    if *muted { "gemutet" } else { "entmutet" }
                )
            }
            ObsAudioAction::SoloCategory { category } => {
                valid_category(category)?;
                for (name, kind) in &inputs {
                    run(self.set_mute(name, kind != category).await, name);
                }
                match category.as_str() {
                    "microphone" => "Nur Mikrofone sind aktiv.".into(),
                    "game" => "Nur Spiel/Desktop ist aktiv.".into(),
                    "music" => "Nur Musik ist aktiv.".into(),
                    _ => "Nur Browser/Alerts sind aktiv.".into(),
                }
            }
            ObsAudioAction::MuteCategory { category, muted } => {
                valid_category(category)?;
                for (name, _) in inputs.iter().filter(|(_, kind)| kind == category) {
                    run(self.set_mute(name, *muted).await, name);
                }
                format!(
                    "Audiogruppe: {applied} Quellen {}.",
                    if *muted { "gemutet" } else { "entmutet" }
                )
            }
            ObsAudioAction::SetCategoryVolume {
                category,
                volume_db,
            } => {
                valid_category(category)?;
                if !volume_db.is_finite() {
                    return Err(ModuleError::Message("Ungültiger Gruppenpegel.".into()));
                }
                let db = volume_db.clamp(MIN_DB, MAX_DB);
                for (name, _) in inputs.iter().filter(|(_, kind)| kind == category) {
                    let ok = self
                        .send_request(
                            "SetInputVolume",
                            Some(json!({"inputName":name,"inputVolumeDb":db})),
                        )
                        .await
                        .is_ok();
                    run(ok, name);
                }
                format!("Gruppenpegel auf {db:.1} dB gesetzt ({applied} Quellen).")
            }
        };
        let message = with_failures(message, &failed);
        Ok(AudioBatchResult {
            applied,
            failed,
            message,
        })
    }

    async fn set_mute(&self, name: &str, muted: bool) -> bool {
        self.send_request(
            "SetInputMute",
            Some(json!({"inputName":name,"inputMuted":muted})),
        )
        .await
        .is_ok()
    }

    /// Reads every input with audio properties; inputs without audio are skipped.
    pub async fn capture_audio_profile(&self) -> ModuleResult<Vec<AudioProfileEntry>> {
        let mut entries = Vec::new();
        for (name, _) in self.categorized_inputs().await? {
            let data = Some(json!({"inputName":name}));
            let read = async {
                let mute = self.send_request("GetInputMute", data.clone()).await?;
                let volume = self.send_request("GetInputVolume", data.clone()).await?;
                let monitor = self
                    .send_request("GetInputAudioMonitorType", data.clone())
                    .await?;
                let sync = self
                    .send_request("GetInputAudioSyncOffset", data.clone())
                    .await?;
                Ok::<_, ModuleError>(AudioProfileEntry {
                    input_name: name.clone(),
                    volume_db: volume["inputVolumeDb"].as_f64().unwrap_or_default(),
                    muted: mute["inputMuted"].as_bool().unwrap_or_default(),
                    monitor_type: monitor["monitorType"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(monitor_none),
                    sync_offset_milliseconds: sync["inputAudioSyncOffset"]
                        .as_i64()
                        .unwrap_or_default(),
                })
            };
            if let Ok(entry) = read.await {
                entries.push(entry);
            }
        }
        if entries.is_empty() {
            return Err(ModuleError::Message(
                "OBS meldet keine steuerbaren Audioquellen für das Profil.".into(),
            ));
        }
        Ok(entries)
    }

    pub async fn apply_audio_profile(
        &self,
        name: &str,
        entries: &[AudioProfileEntry],
    ) -> ModuleResult<AudioBatchResult> {
        let existing: Vec<String> = self
            .categorized_inputs()
            .await?
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let mut applied = 0;
        let mut failed = Vec::new();
        for entry in entries {
            if !existing
                .iter()
                .any(|input| input.eq_ignore_ascii_case(&entry.input_name))
            {
                failed.push(entry.input_name.clone());
                continue;
            }
            let input = &entry.input_name;
            let steps: [(&str, Value); 4] = [
                (
                    "SetInputVolume",
                    json!({"inputName":input,"inputVolumeDb":entry.volume_db.clamp(MIN_DB, MAX_DB)}),
                ),
                (
                    "SetInputMute",
                    json!({"inputName":input,"inputMuted":entry.muted}),
                ),
                (
                    "SetInputAudioMonitorType",
                    json!({"inputName":input,"monitorType":entry.monitor_type}),
                ),
                (
                    "SetInputAudioSyncOffset",
                    json!({"inputName":input,"inputAudioSyncOffset":entry.sync_offset_milliseconds.clamp(MIN_SYNC_MS, MAX_SYNC_MS)}),
                ),
            ];
            let mut ok = true;
            for (request, data) in steps {
                if self.send_request(request, Some(data)).await.is_err() {
                    ok = false;
                    break;
                }
            }
            if ok {
                applied += 1;
            } else {
                failed.push(input.clone());
            }
        }
        let message = if failed.is_empty() {
            format!("Profil „{name}“ vollständig angewendet ({applied} Quellen).")
        } else {
            format!(
                "Profil angewendet: {applied} erfolgreich, {} nicht verfügbar.",
                failed.len()
            )
        };
        Ok(AudioBatchResult {
            applied,
            failed,
            message,
        })
    }
}

/// Settings helpers working on raw `Obs.AudioProfiles` values to keep unknown fields.
pub fn profiles(settings: &Value) -> Vec<Value> {
    settings["Obs"]["AudioProfiles"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

pub fn profile_entries(settings: &Value, name: &str) -> ModuleResult<Vec<AudioProfileEntry>> {
    let profile = profiles(settings)
        .into_iter()
        .find(|p| {
            p["Name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .ok_or_else(|| ModuleError::Message(format!("Audio-Profil „{name}“ existiert nicht")))?;
    serde_json::from_value(profile["Inputs"].clone())
        .map_err(|e| ModuleError::Message(format!("Audio-Profil „{name}“ ist ungültig: {e}")))
}

/// Replaces (case-insensitive) or removes a profile; `entries = None` deletes.
pub fn with_profile(
    settings: &Value,
    name: &str,
    entries: Option<&[AudioProfileEntry]>,
) -> ModuleResult<Value> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ModuleError::Message(
            "Bitte einen Namen für das Audio-Profil eingeben.".into(),
        ));
    }
    let mut next = settings.clone();
    let mut list: Vec<Value> = profiles(settings)
        .into_iter()
        .filter(|p| {
            !p["Name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .collect();
    if let Some(entries) = entries {
        list.push(json!({"Name":name,"Inputs":entries}));
    }
    if !next["Obs"].is_object() {
        next["Obs"] = json!({});
    }
    next["Obs"]["AudioProfiles"] = Value::Array(list);
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_settings_replace_case_insensitive_and_keep_other_profiles() {
        let settings = json!({"Obs":{"Host":"h","AudioProfiles":[
            {"Name":"Talk","Inputs":[],"Extra":1},
            {"Name":"Game","Inputs":[{"InputName":"Desktop","VolumeDb":-3.0}],"Extra":2}
        ]}});
        let entry = AudioProfileEntry {
            input_name: "Mic".into(),
            volume_db: 0.0,
            muted: false,
            monitor_type: monitor_none(),
            sync_offset_milliseconds: 0,
        };
        let next = with_profile(&settings, " talk ", Some(std::slice::from_ref(&entry))).unwrap();
        let list = profiles(&next);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["Extra"], 2);
        assert_eq!(list[1]["Name"], "talk");
        assert_eq!(next["Obs"]["Host"], "h");
        assert_eq!(profile_entries(&next, "TALK").unwrap(), vec![entry]);
        let game = profile_entries(&settings, "game").unwrap();
        assert_eq!(game[0].monitor_type, "OBS_MONITORING_TYPE_NONE");
        let deleted = with_profile(&next, "Game", None).unwrap();
        assert_eq!(profiles(&deleted).len(), 1);
        assert!(with_profile(&settings, "  ", None).is_err());
        assert!(profile_entries(&settings, "missing").is_err());
    }
}
