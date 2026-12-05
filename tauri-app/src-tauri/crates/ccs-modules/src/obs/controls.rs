use super::ObsClient;
use crate::{ModuleError, ModuleResult};
use ccs_overlay_server::{CanvasBrowserSource, ObsDockError, ObsDockFuture};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

enum OverlayInput {
    New,
    Existing { update_settings: bool },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ObsControl {
    StartStream,
    StopStream,
    StartRecord,
    StopRecord,
    PauseRecord,
    ResumeRecord,
    StartReplayBuffer,
    StopReplayBuffer,
    SaveReplayBuffer,
    StartVirtualCam,
    StopVirtualCam,
    SetProfile {
        profile_name: String,
    },
    SetSceneCollection {
        scene_collection_name: String,
    },
    SetTransition {
        transition_name: String,
    },
    SetTransitionDuration {
        transition_duration: u32,
    },
    SetMute {
        input_name: String,
        input_muted: bool,
    },
    SetVolume {
        input_name: String,
        input_volume_db: f64,
    },
    SetMonitor {
        input_name: String,
        monitor_type: String,
    },
    SetSyncOffset {
        input_name: String,
        input_audio_sync_offset: i64,
    },
    SetVisibility {
        scene_name: String,
        scene_item_id: i64,
        scene_item_enabled: bool,
    },
    SetLocked {
        scene_name: String,
        scene_item_id: i64,
        scene_item_locked: bool,
    },
    SetIndex {
        scene_name: String,
        scene_item_id: i64,
        scene_item_index: u32,
    },
    SetTransform {
        scene_name: String,
        scene_item_id: i64,
        scene_item_transform: Value,
    },
    SetFilter {
        source_name: String,
        filter_name: String,
        filter_enabled: bool,
    },
    SetInputSettings {
        input_name: String,
        input_settings: Value,
    },
    RestartMedia {
        input_name: String,
    },
    StopMedia {
        input_name: String,
    },
    RefreshBrowser {
        input_name: String,
    },
}

impl ObsControl {
    pub fn request(&self) -> (&'static str, Value) {
        let name = match self {
            Self::StartStream => "StartStream",
            Self::StopStream => "StopStream",
            Self::StartRecord => "StartRecord",
            Self::StopRecord => "StopRecord",
            Self::PauseRecord => "PauseRecord",
            Self::ResumeRecord => "ResumeRecord",
            Self::StartReplayBuffer => "StartReplayBuffer",
            Self::StopReplayBuffer => "StopReplayBuffer",
            Self::SaveReplayBuffer => "SaveReplayBuffer",
            Self::StartVirtualCam => "StartVirtualCam",
            Self::StopVirtualCam => "StopVirtualCam",
            Self::SetProfile { .. } => "SetCurrentProfile",
            Self::SetSceneCollection { .. } => "SetCurrentSceneCollection",
            Self::SetTransition { .. } => "SetCurrentSceneTransition",
            Self::SetTransitionDuration { .. } => "SetCurrentSceneTransitionDuration",
            Self::SetMute { .. } => "SetInputMute",
            Self::SetVolume { .. } => "SetInputVolume",
            Self::SetMonitor { .. } => "SetInputAudioMonitorType",
            Self::SetSyncOffset { .. } => "SetInputAudioSyncOffset",
            Self::SetVisibility { .. } => "SetSceneItemEnabled",
            Self::SetLocked { .. } => "SetSceneItemLocked",
            Self::SetIndex { .. } => "SetSceneItemIndex",
            Self::SetTransform { .. } => "SetSceneItemTransform",
            Self::SetFilter { .. } => "SetSourceFilterEnabled",
            Self::SetInputSettings { .. } => "SetInputSettings",
            Self::RestartMedia { .. } | Self::StopMedia { .. } => "TriggerMediaInputAction",
            Self::RefreshBrowser { .. } => "PressInputPropertiesButton",
        };
        let mut data = serde_json::to_value(self).expect("serializable OBS control");
        data.as_object_mut().unwrap().remove("action");
        if matches!(self, Self::SetInputSettings { .. }) {
            data["overlay"] = json!(true);
        }
        match self {
            Self::RestartMedia { .. } => {
                data["mediaAction"] = json!("OBS_WEBSOCKET_MEDIA_INPUT_ACTION_RESTART")
            }
            Self::StopMedia { .. } => {
                data["mediaAction"] = json!("OBS_WEBSOCKET_MEDIA_INPUT_ACTION_STOP")
            }
            Self::RefreshBrowser { .. } => data["propertyName"] = json!("refreshnocache"),
            _ => {}
        }
        (name, data)
    }
}

impl ObsClient {
    /// User-approved app start: select the configured scene before starting OBS.
    /// Session and music remain driven by actual OBS output events/status.
    pub async fn start_stream_with_scene(&self, scene: &str) -> ModuleResult<Value> {
        let status = self.send_request("GetStreamStatus", None).await?;
        match status["outputActive"].as_bool() {
            Some(false) => {}
            Some(true) => {
                return Err(crate::ModuleError::Message(
                    "OBS-Stream läuft bereits".into(),
                ))
            }
            None => {
                return Err(crate::ModuleError::Message(
                    "OBS-Streamstatus unbekannt".into(),
                ))
            }
        }
        if !scene.trim().is_empty() {
            self.set_current_program_scene(scene).await?;
        }
        self.control(ObsControl::StartStream).await
    }
    pub async fn control(&self, control: ObsControl) -> ModuleResult<Value> {
        if let ObsControl::RestartMedia { input_name }
        | ObsControl::StopMedia { input_name }
        | ObsControl::RefreshBrowser { input_name } = &control
        {
            if input_name.trim().is_empty() {
                return Err(crate::ModuleError::Message("OBS-Quellenname fehlt".into()));
            }
            // UI snapshots may be stale after collection/source changes. Validate
            // the current OBS input kind before sending the irreversible request.
            let inputs = self.send_request("GetInputList", None).await?;
            let entries = inputs["inputs"]
                .as_array()
                .ok_or_else(|| crate::ModuleError::Message("Ungültige OBS-Quellenliste".into()))?;
            let input = entries
                .iter()
                .find(|input| input["inputName"] == input_name.as_str())
                .ok_or_else(|| {
                    crate::ModuleError::Message(format!(
                        "OBS-Quelle „{input_name}“ existiert nicht mehr"
                    ))
                })?;
            let kind = input["unversionedInputKind"]
                .as_str()
                .filter(|kind| !kind.is_empty())
                .or_else(|| input["inputKind"].as_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let supported = if matches!(control, ObsControl::RefreshBrowser { .. }) {
                kind.contains("browser")
            } else {
                ["ffmpeg", "vlc", "media"]
                    .iter()
                    .any(|part| kind.contains(part))
            };
            if !supported {
                return Err(crate::ModuleError::Message(
                    "Diese Aktion ist für die aktuelle OBS-Quellenart nicht verfügbar".into(),
                ));
            }
        }
        let (name, data) = control.request();
        self.send_request(name, Some(data)).await
    }
    /// Explicit user action: create a browser source or update its URL and dimensions.
    /// Existing scene-item visibility, transforms, filters and other input settings survive.
    pub async fn ensure_overlay_source(
        &self,
        scene: &str,
        input: &str,
        url: &str,
        width: u32,
        height: u32,
    ) -> ModuleResult<Value> {
        if scene.trim().is_empty() || input.trim().is_empty() {
            return Err(ModuleError::Message(
                "Szene, Quellenname und gültige Canvas-Größe sind erforderlich.".into(),
            ));
        }
        let settings = overlay_source_settings(url, width, height)?;
        let _setup = self.overlay_source_setup.lock().await;
        let scenes = self.get_scene_list().await?;
        if !scenes.iter().any(|s| s.name == scene) {
            return Err(ModuleError::Message(
                "OBS-Zielszene existiert nicht.".into(),
            ));
        }
        let entries = self.overlay_inputs().await?;
        let existing = entries.iter().find(|entry| entry["inputName"] == input);
        if existing.is_some_and(|entry| !is_browser_source(entry)) {
            return Err(ModuleError::Message(
                "Dieser Quellenname gehört zu einer anderen Quellenart.".into(),
            ));
        }
        let operation = if existing.is_some() {
            OverlayInput::Existing {
                update_settings: true,
            }
        } else {
            OverlayInput::New
        };
        self.install_overlay_source(scene, input, settings, operation)
            .await
    }

    async fn overlay_inputs(&self) -> ModuleResult<Vec<Value>> {
        let inputs = self.send_request("GetInputList", None).await?;
        inputs["inputs"]
            .as_array()
            .cloned()
            .ok_or_else(|| ModuleError::Message("Ungültige OBS-Quellenliste".into()))
    }

    async fn program_scene_name(&self) -> ModuleResult<String> {
        let data = self.send_request("GetSceneList", None).await?;
        data["currentProgramSceneName"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| ModuleError::Message("Keine aktive OBS-Programmszene verfügbar.".into()))
    }

    async fn check_dock_scene(&self, scene: &str) -> Result<(), ObsDockError> {
        let active = self
            .program_scene_name()
            .await
            .map_err(|err| ObsDockError::Unavailable(err.to_string()))?;
        if scene != active {
            return Err(ObsDockError::SceneChanged);
        }
        Ok(())
    }

    async fn add_dock_overlay(
        &self,
        scene: String,
        source: CanvasBrowserSource,
    ) -> Result<Value, ObsDockError> {
        let settings = overlay_source_settings(&source.url, source.width, source.height)
            .map_err(|err| ObsDockError::Source(err.to_string()))?;
        let _setup = self.overlay_source_setup.lock().await;
        self.check_dock_scene(&scene).await?;
        let entries = self
            .overlay_inputs()
            .await
            .map_err(|err| ObsDockError::Source(err.to_string()))?;
        const PREFIX: &str = "CastingCouch · ";
        // Compare canvas URLs before reusing a source. Names in OBS can collide.
        for entry in entries.iter().filter(|entry| is_browser_source(entry)) {
            let Some(name) = entry["inputName"]
                .as_str()
                .filter(|name| name.starts_with(PREFIX))
            else {
                continue;
            };
            let current = self
                .send_request("GetInputSettings", Some(json!({"inputName":name})))
                .await
                .map_err(|err| ObsDockError::Source(err.to_string()))?;
            let current = &current["inputSettings"];
            if current["url"] == settings["url"] {
                let update = current["width"] != settings["width"]
                    || current["height"] != settings["height"];
                self.check_dock_scene(&scene).await?;
                return self
                    .install_overlay_source(
                        &scene,
                        name,
                        settings,
                        OverlayInput::Existing {
                            update_settings: update,
                        },
                    )
                    .await
                    .map_err(|err| ObsDockError::Source(err.to_string()));
            }
        }
        let base_name = format!("{PREFIX}{}", source.name);
        let names: HashSet<_> = entries
            .iter()
            .filter_map(|entry| entry["inputName"].as_str())
            .collect();
        let mut name = base_name.clone();
        for suffix in 2.. {
            if !names.contains(name.as_str()) {
                break;
            }
            name = format!("{base_name} ({suffix})");
        }
        self.check_dock_scene(&scene).await?;
        self.install_overlay_source(&scene, &name, settings, OverlayInput::New)
            .await
            .map_err(|err| ObsDockError::Source(err.to_string()))
    }

    async fn install_overlay_source(
        &self,
        scene: &str,
        input: &str,
        settings: Value,
        operation: OverlayInput,
    ) -> ModuleResult<Value> {
        let url = settings["url"].clone();
        if let OverlayInput::Existing { update_settings } = operation {
            let items = self
                .send_request("GetSceneItemList", Some(json!({"sceneName":scene})))
                .await?;
            let items = items["sceneItems"].as_array().ok_or_else(|| {
                crate::ModuleError::Message("Ungültige OBS-Szenenelemente".into())
            })?;
            if update_settings {
                self.send_request(
                    "SetInputSettings",
                    Some(json!({"inputName":input,"inputSettings":settings,"overlay":true})),
                )
                .await?;
            }
            let attached = items.iter().any(|i| i["sourceName"] == input);
            if !attached {
                self.send_request(
                    "CreateSceneItem",
                    Some(json!({"sceneName":scene,"sourceName":input,"sceneItemEnabled":true})),
                )
                .await?;
            }
            Ok(
                json!({"created":false,"attached":!attached,"updated":update_settings,"inputName":input,"sceneName":scene,"url":url}),
            )
        } else {
            self.send_request("CreateInput",Some(json!({"sceneName":scene,"inputName":input,"inputKind":"browser_source","inputSettings":settings,"sceneItemEnabled":true}))).await?;
            Ok(
                json!({"created":true,"attached":true,"inputName":input,"sceneName":scene,"url":url}),
            )
        }
    }
    pub async fn output_status(&self) -> ModuleResult<Value> {
        let (stream, record, replay, camera, stats) = tokio::join!(
            self.send_request("GetStreamStatus", None),
            self.send_request("GetRecordStatus", None),
            self.send_request("GetReplayBufferStatus", None),
            self.send_request("GetVirtualCamStatus", None),
            self.send_request("GetStats", None),
        );
        let mut result = json!({"errors":{}});
        for (key, response) in [
            ("stream", stream),
            ("record", record),
            ("replay", replay),
            ("camera", camera),
            ("stats", stats),
        ] {
            match response {
                Ok(value) => result[key] = value,
                Err(error) => {
                    result[key] = Value::Null;
                    result["errors"][key] = json!(error.to_string());
                }
            }
        }
        Ok(result)
    }
    pub async fn video_settings(&self) -> ModuleResult<Value> {
        let mut value = self.send_request("GetVideoSettings", None).await?;
        value["connected"] = json!(true);
        Ok(value)
    }
    pub async fn preview_png(&self) -> ModuleResult<Vec<u8>> {
        use base64::Engine;
        let scene = self
            .current_program_scene()
            .await
            .ok_or_else(|| crate::ModuleError::Message("Keine OBS-Szene aktiv".into()))?;
        let value = self
            .send_request(
                "GetSourceScreenshot",
                Some(json!({"sourceName":scene,"imageFormat":"png","imageWidth":960})),
            )
            .await?;
        let encoded = value["imageData"]
            .as_str()
            .and_then(|s| s.strip_prefix("data:image/png;base64,"))
            .ok_or_else(|| crate::ModuleError::Message("OBS lieferte kein PNG".into()))?;
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|e| crate::ModuleError::Message(e.to_string()))
    }
}

fn overlay_source_settings(url: &str, width: u32, height: u32) -> ModuleResult<Value> {
    if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
        return Err(ModuleError::Message(
            "Szene, Quellenname und gültige Canvas-Größe sind erforderlich.".into(),
        ));
    }
    let address = url::Url::parse(url).map_err(|err| ModuleError::Message(err.to_string()))?;
    if address.scheme() != "http"
        || address.host_str() != Some("127.0.0.1")
        || !address.path().starts_with("/view/")
    {
        return Err(ModuleError::Message("Lokale Canvas-URL erwartet.".into()));
    }
    Ok(json!({"url":url,"width":width,"height":height}))
}

fn is_browser_source(input: &Value) -> bool {
    input["inputKind"] == "browser_source" || input["unversionedInputKind"] == "browser_source"
}

impl ccs_overlay_server::ObsOverlayProvider for ObsClient {
    fn video_settings(&self) -> ccs_overlay_server::OverlayFuture<'_, Value> {
        Box::pin(async { self.video_settings().await.map_err(|e| e.to_string()) })
    }
    fn preview(&self) -> ccs_overlay_server::OverlayFuture<'_, Vec<u8>> {
        Box::pin(async { self.preview_png().await.map_err(|e| e.to_string()) })
    }
    fn program_scene(&self) -> ccs_overlay_server::OverlayFuture<'_, String> {
        Box::pin(async {
            self.program_scene_name()
                .await
                .map_err(|err| err.to_string())
        })
    }
    fn add_to_program_scene(
        &self,
        scene: String,
        source: CanvasBrowserSource,
    ) -> ObsDockFuture<'_> {
        Box::pin(self.add_dock_overlay(scene, source))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_use_obs_v5_request_fields() {
        let control: ObsControl = serde_json::from_value(json!({"action":"set_visibility","sceneName":"Live","sceneItemId":42,"sceneItemEnabled":false})).unwrap();
        let (name, data) = control.request();
        assert_eq!(name, "SetSceneItemEnabled");
        assert_eq!(
            data,
            json!({"sceneName":"Live","sceneItemId":42,"sceneItemEnabled":false})
        );
        assert_eq!(
            ObsControl::StartRecord.request(),
            ("StartRecord", json!({}))
        );
        assert!(
            serde_json::from_value::<ObsControl>(json!({"action":"ExecuteArbitrary"})).is_err()
        );
    }
}
