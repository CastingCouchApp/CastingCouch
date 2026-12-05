use ccs_modules::obs::{AudioProfileEntry, ObsAudioAction, ObsClient};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio_tungstenite::tungstenite::Message;

/// OBS fake with one input of every C# audio category plus a camera without audio.
async fn server() -> (
    Arc<ObsClient>,
    Arc<Mutex<Vec<Value>>>,
    tokio::task::JoinHandle<()>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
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
        while let Some(Ok(Message::Text(text))) = ws.next().await {
            let req: Value = serde_json::from_str(&text).unwrap();
            let d = &req["d"];
            let kind = d["requestType"].as_str().unwrap_or("");
            let input = d["requestData"]["inputName"].as_str().unwrap_or("");
            recorded.lock().unwrap().push(d.clone());
            // The camera has no audio; the broken input rejects every mutation.
            let failed = (input == "Camera" && kind.contains("Input") && kind != "GetInputList")
                || (input == "Broken Mic" && kind.starts_with("Set"));
            let data = match kind {
                "GetInputList" => json!({"inputs":[
                    {"inputName":"Mic","inputKind":"wasapi_input_capture"},
                    {"inputName":"Broken Mic","inputKind":"wasapi_input_capture"},
                    {"inputName":"Desktop Audio","inputKind":"wasapi_output_capture"},
                    {"inputName":"Spotify","inputKind":"wasapi_process_output_capture"},
                    {"inputName":"Alerts","inputKind":"browser_source"},
                    {"inputName":"Camera","inputKind":"dshow_input"}
                ]}),
                "GetInputMute" => json!({"inputMuted": input == "Spotify"}),
                "GetInputVolume" => json!({"inputVolumeDb":-6.5,"inputVolumeMul":0.47}),
                "GetInputAudioMonitorType" => {
                    json!({"monitorType":"OBS_MONITORING_TYPE_MONITOR_ONLY"})
                }
                "GetInputAudioSyncOffset" => json!({"inputAudioSyncOffset":40}),
                _ => json!({}),
            };
            ws.send(Message::Text(json!({"op":7,"d":{"requestType":kind,"requestId":d["requestId"],"requestStatus":{"result":!failed,"code":if failed {600}else{100},"comment":if failed {"no audio"}else{""}},"responseData":data}}).to_string().into())).await.unwrap();
        }
    });
    let obs = ObsClient::new_shared("127.0.0.1", port);
    obs.connect_simple("127.0.0.1", port, None, false)
        .await
        .unwrap();
    (obs, requests, task)
}

fn sets(requests: &Arc<Mutex<Vec<Value>>>, kind: &str) -> Vec<(String, Value)> {
    let mut list = requests.lock().unwrap();
    let result = list
        .iter()
        .filter(|r| r["requestType"] == kind)
        .map(|r| {
            let data = &r["requestData"];
            let value = data
                .as_object()
                .unwrap()
                .iter()
                .find(|(key, _)| *key != "inputName")
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Null);
            (data["inputName"].as_str().unwrap().to_owned(), value)
        })
        .collect();
    list.clear();
    result
}

#[tokio::test]
async fn group_actions_follow_csharp_categories_and_report_failures() {
    let (obs, requests, task) = server().await;
    let action: ObsAudioAction =
        serde_json::from_value(json!({"action":"mute_all","muted":true})).unwrap();
    let result = obs.audio_action(action).await.unwrap();
    assert_eq!(result.applied, 4);
    assert_eq!(result.failed, vec!["Broken Mic", "Camera"]);
    assert_eq!(
        result.message,
        "Alle Audioquellen: 4 Quellen gemutet. Fehlgeschlagen: Broken Mic, Camera."
    );
    assert_eq!(sets(&requests, "SetInputMute").len(), 6);

    let solo: ObsAudioAction =
        serde_json::from_value(json!({"action":"solo_category","category":"microphone"})).unwrap();
    let result = obs.audio_action(solo).await.unwrap();
    assert_eq!(
        result.message.split('.').next().unwrap(),
        "Nur Mikrofone sind aktiv"
    );
    let muted = sets(&requests, "SetInputMute");
    assert!(muted.contains(&("Mic".into(), json!(false))));
    assert!(muted.contains(&("Desktop Audio".into(), json!(true))));
    assert!(muted.contains(&("Spotify".into(), json!(true))));
    assert!(muted.contains(&("Alerts".into(), json!(true))));

    let game: ObsAudioAction =
        serde_json::from_value(json!({"action":"solo_category","category":"game"})).unwrap();
    assert!(obs
        .audio_action(game)
        .await
        .unwrap()
        .message
        .starts_with("Nur Spiel/Desktop ist aktiv"));
    sets(&requests, "SetInputMute");

    let group: ObsAudioAction =
        serde_json::from_value(json!({"action":"mute_category","category":"music","muted":false}))
            .unwrap();
    let result = obs.audio_action(group).await.unwrap();
    assert_eq!(result.applied, 1);
    assert_eq!(
        sets(&requests, "SetInputMute"),
        vec![("Spotify".into(), json!(false))]
    );
    assert_eq!(result.message, "Audiogruppe: 1 Quellen entmutet.");

    let volume: ObsAudioAction = serde_json::from_value(
        json!({"action":"set_category_volume","category":"game","volumeDb":-250.0}),
    )
    .unwrap();
    let result = obs.audio_action(volume).await.unwrap();
    assert_eq!(
        sets(&requests, "SetInputVolume"),
        vec![
            ("Desktop Audio".into(), json!(-100.0)),
            ("Camera".into(), json!(-100.0))
        ]
    );
    assert_eq!(
        result.message,
        "Gruppenpegel auf -100.0 dB gesetzt (1 Quellen). Fehlgeschlagen: Camera."
    );
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}

#[tokio::test]
async fn audio_profiles_capture_audio_inputs_and_apply_with_csharp_limits() {
    let (obs, requests, task) = server().await;
    let profile = obs.capture_audio_profile().await.unwrap();
    let names: Vec<_> = profile.iter().map(|e| e.input_name.as_str()).collect();
    // Inputs without audio properties are skipped, like the C# capture loop.
    assert_eq!(
        names,
        vec!["Mic", "Broken Mic", "Desktop Audio", "Spotify", "Alerts"]
    );
    let spotify = serde_json::to_value(&profile[3]).unwrap();
    assert_eq!(
        spotify,
        json!({"InputName":"Spotify","VolumeDb":-6.5,"Muted":true,"MonitorType":"OBS_MONITORING_TYPE_MONITOR_ONLY","SyncOffsetMilliseconds":40})
    );
    requests.lock().unwrap().clear();

    let entries: Vec<AudioProfileEntry> = serde_json::from_value(json!([
        {"InputName":"Mic","VolumeDb":40.0,"Muted":false,"MonitorType":"OBS_MONITORING_TYPE_NONE","SyncOffsetMilliseconds":-5000},
        {"InputName":"Gone","VolumeDb":0.0,"Muted":true,"MonitorType":"OBS_MONITORING_TYPE_NONE","SyncOffsetMilliseconds":0},
        {"InputName":"Broken Mic","VolumeDb":0.0,"Muted":true}
    ]))
    .unwrap();
    let result = obs.apply_audio_profile("Talk", &entries).await.unwrap();
    assert_eq!(result.applied, 1);
    assert_eq!(result.failed, vec!["Gone", "Broken Mic"]);
    assert_eq!(
        result.message,
        "Profil angewendet: 1 erfolgreich, 2 nicht verfügbar."
    );
    assert_eq!(
        sets(&requests, "SetInputVolume")[0],
        ("Mic".into(), json!(26.0))
    );
    requests.lock().unwrap().clear();
    let result = obs
        .apply_audio_profile("Talk", &entries[..1])
        .await
        .unwrap();
    assert_eq!(
        result.message,
        "Profil „Talk“ vollständig angewendet (1 Quellen)."
    );
    let offsets = sets(&requests, "SetInputAudioSyncOffset");
    assert_eq!(offsets, vec![("Mic".into(), json!(-950))]);
    obs.disconnect().await.unwrap();
    task.await.unwrap();
}
