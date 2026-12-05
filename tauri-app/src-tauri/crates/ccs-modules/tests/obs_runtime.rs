use ccs_core::AppSettings;
use ccs_modules::{
    alerts::{AlertEngine, MemorySettingsStore},
    obs::{ObsClient, ObsControl, ObsQuery},
    overlay_bridge::OverlayEventBridge,
};
use ccs_overlay_server::RealtimeHub;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio_tungstenite::tungstenite::Message;

async fn server(
    fail: &str,
) -> (
    Arc<ObsClient>,
    Arc<Mutex<Vec<Value>>>,
    tokio::task::JoinHandle<()>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let fail = fail.to_string();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = requests.clone();
    let task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
        ws.send(Message::Text(
            json!({"op":0,"d":{"obsWebSocketVersion":"5.6.0","rpcVersion":1}})
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        ws.next().await.unwrap().unwrap();
        ws.send(Message::Text(
            json!({"op":2,"d":{"negotiatedRpcVersion":1}})
                .to_string()
                .into(),
        ))
        .await
        .unwrap();
        let mut dock_url = None;
        while let Some(Ok(Message::Text(text))) = ws.next().await {
            let req: Value = serde_json::from_str(&text).unwrap();
            let d = &req["d"];
            let kind = d["requestType"].as_str().unwrap_or("");
            if fail == "StreamEvents" && matches!(kind, "StartStream" | "StopStream") {
                for phase in [
                    if kind == "StartStream" {
                        "OBS_WEBSOCKET_OUTPUT_STARTING"
                    } else {
                        "OBS_WEBSOCKET_OUTPUT_STOPPING"
                    },
                    if kind == "StartStream" {
                        "OBS_WEBSOCKET_OUTPUT_STARTED"
                    } else {
                        "OBS_WEBSOCKET_OUTPUT_STOPPED"
                    },
                ] {
                    ws.send(Message::Text(json!({"op":5,"d":{"eventType":"StreamStateChanged","eventData":{"outputActive":kind=="StartStream","outputState":phase}}}).to_string().into())).await.unwrap();
                }
            }
            recorded.lock().unwrap().push(d.clone());
            let failed = kind == fail
                || (fail == "HideSources"
                    && kind == "SetSceneItemEnabled"
                    && d["requestData"]["sceneItemEnabled"] == false);
            let data = match kind {
                "GetSceneList" => {
                    json!({"currentProgramSceneName":"Live","scenes":[{"sceneName":"Live","sceneIndex":0},{"sceneName":"_alerts","sceneIndex":1}]})
                }
                "GetStreamStatus" => json!({"outputActive":true,"outputDuration":120000}),
                "GetRecordStatus" | "GetReplayBufferStatus" | "GetVirtualCamStatus" => {
                    json!({"outputActive":false})
                }
                "GetInputList" if fail == "Dock" => {
                    let mut inputs = vec![
                        json!({"inputName":"CastingCouch · Pause","inputKind":"browser_source"}),
                    ];
                    if dock_url.is_some() {
                        inputs.push(json!({"inputName":"CastingCouch · Pause (2)","inputKind":"browser_source"}));
                    }
                    json!({"inputs":inputs})
                }
                "GetInputSettings" if fail == "Dock" => {
                    let url = if d["requestData"]["inputName"] == "CastingCouch · Pause" {
                        "https://example.test/other"
                    } else {
                        dock_url.as_deref().unwrap()
                    };
                    json!({"inputSettings":{"url":url,"width":1280,"height":720}})
                }
                "CreateInput" if fail == "Dock" => {
                    dock_url = Some(
                        d["requestData"]["inputSettings"]["url"]
                            .as_str()
                            .unwrap()
                            .to_owned(),
                    );
                    json!({"sceneItemId":21})
                }
                "GetSceneItemList" if fail == "Dock" => {
                    json!({"sceneItems":[{"sourceName":"CastingCouch · Pause (2)","sceneItemId":21,"sceneItemEnabled":false}]})
                }
                "GetInputList" => {
                    json!({"inputs":[{"inputName":"Existing","inputKind":"browser_source"},{"inputName":"Wrong kind","inputKind":"ffmpeg_source"}]})
                }
                "GetSceneItemList" => {
                    json!({"sceneItems":[{"sourceName":"Existing","sceneItemId":20,"sceneItemEnabled":false}]})
                }
                "GetProfileList" => {
                    json!({"currentProfileName":"Streaming","profiles":[{"profileName":"Streaming"}]})
                }
                "GetSceneCollectionList" => {
                    json!({"currentSceneCollectionName":"Main","sceneCollections":[{"sceneCollectionName":"Main"}]})
                }
                "GetSceneItemTransform" => {
                    json!({"sceneItemTransform":{"positionX":12,"positionY":20}})
                }
                "GetInputAudioSyncOffset" => json!({"inputAudioSyncOffset":120}),
                "GetInputAudioMonitorType" => json!({"monitorType":"OBS_MONITORING_TYPE_NONE"}),
                "GetInputMute" => json!({"inputMuted":false}),
                "GetInputVolume" => json!({"inputVolumeDb":-12,"inputVolumeMul":0.25}),
                "GetStats" => json!({"activeFps":60}),
                "GetSceneItemId" => {
                    json!({"sceneItemId":if d["requestData"]["sourceName"]=="ccs_alert_text" {1}else{2}})
                }
                _ => json!({}),
            };
            ws.send(Message::Text(json!({"op":7,"d":{"requestType":kind,"requestId":d["requestId"],"requestStatus":{"result":!failed,"code":if failed {500}else{100},"comment":if failed {"contract failure"}else{""}},"responseData":data}}).to_string().into())).await.unwrap();
        }
    });
    let obs = ObsClient::new_shared("127.0.0.1", port);
    obs.connect_simple("127.0.0.1", port, None, false)
        .await
        .unwrap();
    (obs, requests, task)
}
#[tokio::test]
async fn actual_obs_stream_events_capture_short_sessions_before_any_status_poll() {
    use ccs_modules::stream_history::StreamHistoryRuntime;
    let root = tempfile::tempdir().unwrap();
    let hub = Arc::new(RealtimeHub::new());
    let history = Arc::new(StreamHistoryRuntime::new(root.path().into(), hub.clone()));
    let bridge = OverlayEventBridge::new(hub.clone());
    bridge.set_stream_history(history.clone());
    let (obs, requests, task) = server("StreamEvents").await;
    let captured = history.clone();
    let states = Arc::new(Mutex::new(vec![]));
    let changes = states.clone();
    obs.set_stream_observer(Arc::new(move |event| {
        captured
            .observe_stream_event(event.active, event.at)
            .unwrap();
        changes.lock().unwrap().push(event.active);
    }));
    obs.control(ObsControl::StartStream).await.unwrap();
    assert!(history.snapshot(None).unwrap().active.is_some());
    assert_eq!(hub.live.data.read().unwrap()["stream"]["phase"], "Live");
    assert!(hub.live.data.read().unwrap()["stream"]["startedAt"].is_string());
    bridge.from_twitch(
        "channel.subscription.message",
        "Resub",
        chrono::Utc::now(),
        Default::default(),
    );
    obs.control(ObsControl::StopStream).await.unwrap();
    let snapshot = history.snapshot(None).unwrap();
    assert!(snapshot.active.is_none());
    assert_eq!(snapshot.sessions.len(), 1);
    assert_eq!(snapshot.sessions[0]["NewSubscriptions"], 1);
    assert_eq!(hub.live.data.read().unwrap()["stream"]["phase"], "Idle");
    assert_eq!(*states.lock().unwrap(), vec![true, false]);
    assert_eq!(obs.stream_revision(), 2);
    assert!(!requests
        .lock()
        .unwrap()
        .iter()
        .any(|r| r["requestType"] == "GetStreamStatus"));
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}
#[tokio::test]
async fn optional_output_failure_keeps_stream_status_and_exposes_error() {
    let (obs, _, task) = server("GetVirtualCamStatus").await;
    let status = obs.output_status().await.unwrap();
    assert_eq!(status["stream"]["outputActive"], true);
    assert!(status["camera"].is_null());
    assert!(status["errors"]["camera"]
        .as_str()
        .unwrap()
        .contains("contract failure"));
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn input_catalog_uses_current_obs_names_kinds_and_reports_partial_mute_failure() {
    let (obs, requests, task) = server("GetInputMute").await;
    let query: ObsQuery = serde_json::from_value(json!({"query":"input_catalog"})).unwrap();
    let catalog = obs.query(query.clone()).await.unwrap();
    assert_eq!(catalog["inputs"][0]["inputName"], "Existing");
    assert_eq!(catalog["inputs"][0]["category"], "browser");
    assert_eq!(catalog["inputs"][1]["category"], "game");
    assert!(catalog["inputs"][0]["inputMuted"].is_null());
    assert!(catalog["inputs"][0]["muteError"]
        .as_str()
        .unwrap()
        .contains("contract failure"));
    let names = requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r["requestType"] == "GetInputMute")
        .map(|r| r["requestData"]["inputName"].clone())
        .collect::<Vec<_>>();
    assert_eq!(names, vec![json!("Existing"), json!("Wrong kind")]);
    obs.disconnect().await.unwrap();
    assert!(obs.query(query).await.is_err());
    task.await.unwrap();
    let (obs, _, task) = server("").await;
    let catalog = obs
        .query(serde_json::from_value(json!({"query":"input_catalog"})).unwrap())
        .await
        .unwrap();
    assert_eq!(catalog["inputs"][0]["inputMuted"], false);
    assert!(catalog["inputs"][0]["muteError"].is_null());
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}
#[tokio::test]
async fn stream_failure_keeps_other_outputs_and_stats_available() {
    let (obs, _, task) = server("GetStreamStatus").await;
    let status = obs.output_status().await.unwrap();
    assert!(status["stream"].is_null());
    assert_eq!(status["record"]["outputActive"], false);
    assert_eq!(status["stats"]["activeFps"], 60);
    assert!(status["errors"]["stream"]
        .as_str()
        .unwrap()
        .contains("contract failure"));
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}
#[tokio::test]
async fn alert_stop_hides_existing_sources_without_creating_them() {
    let (obs, requests, task) = server("").await;
    let mut settings = AppSettings::default();
    settings.alerts.inter_alert_delay_milliseconds = 0;
    settings
        .alerts
        .definitions
        .get_mut("Follow")
        .unwrap()
        .duration_seconds = 60;
    settings
        .alerts
        .definitions
        .get_mut("Follow")
        .unwrap()
        .media_path = "contract.mp4".into();
    let engine = AlertEngine::from_memory(
        Arc::new(MemorySettingsStore::new(settings)),
        OverlayEventBridge::new(Arc::new(RealtimeHub::new())),
    );
    engine.attach_obs(obs.clone());
    engine.test_alert("Follow", "Alice").await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if requests.lock().unwrap().iter().any(|r| {
                r["requestType"] == "TriggerMediaInputAction"
                    && r["requestData"]["mediaAction"] == "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_RESTART"
            }) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    engine.stop_current();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while engine.pending_count() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let commands = requests.lock().unwrap().clone();
    assert!(!commands
        .iter()
        .any(|r| r["requestType"] == "CreateInput" || r["requestType"] == "CreateScene"));
    assert!(commands
        .iter()
        .any(|r| r["requestType"] == "TriggerMediaInputAction"
            && r["requestData"]["mediaAction"] == "OBS_WEBSOCKET_MEDIA_INPUT_ACTION_STOP"));
    assert_eq!(
        commands
            .iter()
            .filter(|r| r["requestType"] == "SetSceneItemEnabled"
                && r["requestData"]["sceneItemEnabled"] == false)
            .count(),
        2
    );
    assert!(engine.runtime().await.unwrap().last_error.is_none());
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn overlay_source_creation_and_update_preserve_existing_items() {
    let (obs, requests, task) = server("").await;
    obs.ensure_overlay_source(
        "Live",
        "New overlay",
        "http://127.0.0.1:8765/view/default",
        1920,
        1080,
    )
    .await
    .unwrap();
    obs.ensure_overlay_source(
        "Live",
        "Existing",
        "http://127.0.0.1:9999/view/default",
        1280,
        720,
    )
    .await
    .unwrap();
    let commands = requests.lock().unwrap().clone();
    let create = commands
        .iter()
        .find(|r| r["requestType"] == "CreateInput")
        .unwrap();
    assert_eq!(create["requestData"]["inputKind"], "browser_source");
    assert_eq!(create["requestData"]["inputSettings"]["width"], 1920);
    let update = commands
        .iter()
        .find(|r| r["requestType"] == "SetInputSettings")
        .unwrap();
    assert_eq!(
        update["requestData"]["inputSettings"]["url"],
        "http://127.0.0.1:9999/view/default"
    );
    assert_eq!(update["requestData"]["overlay"], true);
    assert!(!commands.iter().any(
        |r| r["requestType"] == "CreateSceneItem" || r["requestType"] == "SetSceneItemEnabled"
    ));
    assert!(obs
        .ensure_overlay_source(
            "Live",
            "Wrong kind",
            "http://127.0.0.1:8765/view/default",
            1920,
            1080
        )
        .await
        .is_err());
    assert_eq!(
        requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r["requestType"] == "SetInputSettings")
            .count(),
        1
    );
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn obs_dock_serves_its_ui_and_adds_a_canvas_to_the_current_program_scene() {
    use ccs_core::{AppPaths, JsonSettingsStore};
    use ccs_overlay_server::{OverlayLayoutStore, OverlayServer};

    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_root(root.path().into());
    let settings = Arc::new(JsonSettingsStore::new(&paths.settings_file));
    let mut saved = settings.load().await.unwrap();
    saved.overlay.canvases[0].name = "Pause".into();
    let canvas = saved.overlay.canvases[0].id.clone();
    settings.save(&saved).await.unwrap();
    OverlayLayoutStore::new(&paths.overlay_layouts)
        .save(
            &canvas,
            &json!({"canvasWidth":1280,"canvasHeight":720,"items":[]}),
        )
        .await
        .unwrap();
    let hub = Arc::new(RealtimeHub::new());
    let (obs, requests, task) = server("Dock").await;
    *hub.obs.write().unwrap() = Some(obs.clone());
    let dock = OverlayServer::start(settings, paths, hub, 0).await.unwrap();
    let base = format!("http://127.0.0.1:{}", dock.port);
    let http = reqwest::Client::new();
    let response = http.get(format!("{base}/obs-dock")).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert!(response.headers().contains_key("content-security-policy"));
    assert!(response
        .text()
        .await
        .unwrap()
        .contains("Zur Szene hinzufügen"));
    let response = http
        .get(format!("{base}/obs-dock/dock.js"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["content-type"],
        "text/javascript; charset=utf-8"
    );
    let response = http
        .get(format!("{base}/obs-dock/state"))
        .header("origin", "https://example.test")
        .send()
        .await
        .unwrap();
    assert!(!response
        .headers()
        .contains_key("access-control-allow-origin"));
    let state = response.json::<Value>().await.unwrap();
    assert_eq!(state["scene"], "Live");
    assert_eq!(state["canvases"], json!([{"id":canvas,"name":"Pause"}]));

    let add = |canvas_id: &str, scene: &str| {
        http.post(format!("{base}/obs-dock/sources"))
            .json(&json!({"canvasId":canvas_id,"scene":scene}))
    };
    for origin in ["https://example.test", "http://localhost:8765", "null"] {
        assert_eq!(
            add(&canvas, "Live")
                .header("origin", origin)
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
    }
    assert_eq!(add(&canvas, "Live").send().await.unwrap().status(), 403);
    assert_eq!(
        add(&canvas, "Live")
            .header("origin", &base)
            .header("host", "other.test")
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        add("missing", "Live")
            .header("origin", &base)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        add(&canvas, "Preview")
            .header("origin", &base)
            .send()
            .await
            .unwrap()
            .status(),
        409
    );
    assert!(!requests
        .lock()
        .unwrap()
        .iter()
        .any(|r| r["requestType"] == "CreateInput"));

    let submit = || async {
        add(&canvas, "Live")
            .header("origin", &base)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };
    let (first, second) = tokio::join!(submit(), submit());
    assert_ne!(first["created"], second["created"]);
    assert_eq!(first["sceneName"], "Live");
    assert_eq!(second["inputName"], "CastingCouch · Pause (2)");
    let commands = requests.lock().unwrap().clone();
    let creates: Vec<_> = commands
        .iter()
        .filter(|r| r["requestType"] == "CreateInput")
        .collect();
    assert_eq!(creates.len(), 1);
    assert_eq!(
        creates[0]["requestData"],
        json!({
            "sceneName":"Live","inputName":"CastingCouch · Pause (2)","inputKind":"browser_source",
            "inputSettings":{"url":format!("{base}/view/{canvas}"),"width":1280,"height":720},
            "sceneItemEnabled":true
        })
    );
    assert!(!commands.iter().any(
        |r| r["requestType"] == "CreateSceneItem" || r["requestType"] == "SetSceneItemEnabled"
    ));
    assert!(!commands
        .iter()
        .any(|r| r["requestType"] == "SetInputSettings"));

    obs.disconnect().await.unwrap();
    let response = add(&canvas, "Live")
        .header("origin", &base)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 503);
    dock.stop();
    task.await.unwrap();
}

#[tokio::test]
async fn alert_cleanup_errors_are_visible_after_playback_finishes() {
    let (obs, _, task) = server("HideSources").await;
    let mut settings = AppSettings::default();
    settings.alerts.inter_alert_delay_milliseconds = 0;
    settings
        .alerts
        .definitions
        .get_mut("Follow")
        .unwrap()
        .duration_seconds = 0;
    let engine = AlertEngine::from_memory(
        Arc::new(MemorySettingsStore::new(settings)),
        OverlayEventBridge::new(Arc::new(RealtimeHub::new())),
    );
    engine.attach_obs(obs.clone());
    engine.test_alert("Follow", "Alice").await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while engine.pending_count() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(engine
        .runtime()
        .await
        .unwrap()
        .last_error
        .unwrap()
        .contains("contract failure"));
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn management_queries_and_audio_controls_roundtrip_obs_fields() {
    let (obs, requests, task) = server("").await;
    assert_eq!(
        obs.query(ObsQuery::Profiles).await.unwrap()["currentProfileName"],
        "Streaming"
    );
    assert_eq!(
        obs.query(ObsQuery::SceneCollections).await.unwrap()["sceneCollections"][0]
            ["sceneCollectionName"],
        "Main"
    );
    assert_eq!(
        obs.query(ObsQuery::Transform {
            scene_name: "Live".into(),
            scene_item_id: 42
        })
        .await
        .unwrap()["sceneItemTransform"]["positionX"],
        12
    );
    let query: ObsQuery =
        serde_json::from_value(json!({"query":"audio_sync_offset","inputName":"Mic"})).unwrap();
    assert_eq!(obs.query(query).await.unwrap()["inputAudioSyncOffset"], 120);
    obs.control(ObsControl::SetMonitor {
        input_name: "Mic".into(),
        monitor_type: "OBS_MONITORING_TYPE_MONITOR_AND_OUTPUT".into(),
    })
    .await
    .unwrap();
    obs.control(ObsControl::SetSyncOffset {
        input_name: "Mic".into(),
        input_audio_sync_offset: 120,
    })
    .await
    .unwrap();
    obs.control(ObsControl::SetInputSettings {
        input_name: "Existing".into(),
        input_settings: json!({"url":"http://127.0.0.1:8765/view/default"}),
    })
    .await
    .unwrap();
    let commands = requests.lock().unwrap().clone();
    assert!(commands
        .iter()
        .any(|r| r["requestType"] == "GetSceneItemTransform"
            && r["requestData"]["sceneName"] == "Live"
            && r["requestData"]["sceneItemId"] == 42));
    assert!(commands
        .iter()
        .any(|r| r["requestType"] == "SetInputSettings" && r["requestData"]["overlay"] == true));
    assert!(commands
        .iter()
        .any(|r| r["requestType"] == "GetInputAudioSyncOffset"
            && r["requestData"]["inputName"] == "Mic"));
    assert!(commands
        .iter()
        .any(|r| r["requestType"] == "SetInputAudioMonitorType"
            && r["requestData"]["monitorType"] == "OBS_MONITORING_TYPE_MONITOR_AND_OUTPUT"));
    assert!(obs
        .query(ObsQuery::SceneItems {
            scene_name: "".into()
        })
        .await
        .is_err());
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}
#[tokio::test]
async fn failed_audio_query_remains_an_error_not_a_default_value() {
    let (obs, _, task) = server("GetInputMute").await;
    assert!(obs
        .query(ObsQuery::Mute {
            input_name: "Camera".into()
        })
        .await
        .unwrap_err()
        .to_string()
        .contains("contract failure"));
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn alert_layout_keeps_the_legacy_text_and_media_regions() {
    let (obs, requests, task) = server("").await;
    let mut settings = AppSettings::default();
    settings.alerts.inter_alert_delay_milliseconds = 0;
    let definition = settings.alerts.definitions.get_mut("Follow").unwrap();
    definition.duration_seconds = 0;
    definition.media_path = "media.mp4".into();
    definition.x = 100;
    definition.y = 200;
    definition.width = 1000;
    definition.height = 250;
    let engine = AlertEngine::from_memory(
        Arc::new(MemorySettingsStore::new(settings)),
        OverlayEventBridge::new(Arc::new(RealtimeHub::new())),
    );
    engine.attach_obs(obs.clone());
    engine.test_alert("Follow", "Alice").await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while engine.pending_count() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let transforms: Vec<_> = requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r["requestType"] == "SetSceneItemTransform")
        .map(|r| r["requestData"]["sceneItemTransform"].clone())
        .collect();
    assert_eq!(transforms.len(), 2);
    assert_eq!(transforms[0]["positionX"], 470.0);
    assert_eq!(transforms[0]["boundsWidth"], 630.0);
    assert_eq!(transforms[1]["positionX"], 100.0);
    assert_eq!(transforms[1]["boundsWidth"], 340.0);
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn disabling_the_engine_cancels_playback_and_discards_queued_alerts() {
    let (obs, requests, task) = server("").await;
    let mut settings = AppSettings::default();
    settings.alerts.inter_alert_delay_milliseconds = 0;
    settings
        .alerts
        .definitions
        .get_mut("Follow")
        .unwrap()
        .duration_seconds = 60;
    let engine = AlertEngine::from_memory(
        Arc::new(MemorySettingsStore::new(settings)),
        OverlayEventBridge::new(Arc::new(RealtimeHub::new())),
    );
    engine.attach_obs(obs.clone());
    engine.test_alert("Follow", "First").await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while !requests.lock().unwrap().iter().any(|r| {
            r["requestType"] == "SetSceneItemEnabled"
                && r["requestData"]["sceneItemEnabled"] == true
        }) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    engine.test_alert("Follow", "Second").await.unwrap();
    engine.set_runtime(Some(false), None).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(1), async {
        while engine.pending_count() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("disabling must cancel the 60-second alert");
    assert!(engine.runtime().await.unwrap().current_type.is_none());
    assert_eq!(
        requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r["requestType"] == "SetInputSettings")
            .count(),
        1
    );
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn all_selected_twitch_events_render_default_templates_through_obs() {
    let (obs, requests, task) = server("").await;
    let mut settings = AppSettings::default();
    settings.alerts.inter_alert_delay_milliseconds = 0;
    for definition in settings.alerts.definitions.values_mut() {
        definition.duration_seconds = 0;
    }
    let engine = AlertEngine::from_memory(
        Arc::new(MemorySettingsStore::new(settings)),
        OverlayEventBridge::new(Arc::new(RealtimeHub::new())),
    );
    engine.attach_obs(obs.clone());
    for (event, payload, expected) in [
        (
            "channel.follow",
            json!({"user_name":"Alice"}),
            "Alice folgt jetzt!",
        ),
        (
            "channel.subscribe",
            json!({"user_name":"Alice","tier":"1000"}),
            "Alice hat abonniert!",
        ),
        (
            "channel.subscription.message",
            json!({"user_name":"Alice","cumulative_months":12,"message":{"text":"Hi"}}),
            "Alice ist seit 12 Monaten dabei!",
        ),
        (
            "channel.subscription.gift",
            json!({"is_anonymous":true,"total":5}),
            "Anonym verschenkt 5 Subs!",
        ),
        (
            "channel.cheer",
            json!({"user_name":"Alice","bits":500}),
            "Alice cheeret 500 Bits!",
        ),
        (
            "channel.raid",
            json!({"from_broadcaster_user_name":"Raider","viewers":25}),
            "Raid von Raider mit 25 Zuschauern!",
        ),
    ] {
        let data = ccs_modules::overlay_bridge::flatten_event_data(&payload);
        assert_eq!(engine.enqueue_matching(event, &data).await, 1);
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while engine.pending_count() != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let commands = requests.lock().unwrap();
        let text = commands
            .iter()
            .rev()
            .find(|r| r["requestType"] == "SetInputSettings")
            .unwrap();
        assert_eq!(text["requestData"]["inputSettings"]["text"], expected);
    }
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}
