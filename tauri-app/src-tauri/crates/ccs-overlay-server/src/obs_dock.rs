use crate::{ObsDockError, ObsOverlayProvider, OverlayLayoutStore, OverlayState};
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

type DockError = (StatusCode, Json<Value>);

pub fn router(state: OverlayState) -> Router {
    Router::new()
        .route(
            "/obs-dock",
            get(|| async { Html(include_str!("obs_dock.html")) }),
        )
        .route(
            "/obs-dock/dock.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("obs_dock.js"),
                )
            }),
        )
        .route("/obs-dock/state", get(snapshot))
        .route("/obs-dock/sources", post(add_source))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn_with_state(state.clone(), local_dock))
        .with_state(state)
}

async fn local_dock(State(state): State<OverlayState>, request: Request, next: Next) -> Response {
    let authority = format!("127.0.0.1:{}", state.port);
    let origin_authority = if state.port == 80 {
        "127.0.0.1"
    } else {
        &authority
    };
    let origin = format!("http://{origin_authority}");
    let headers = request.headers();
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    if (host != Some(authority.as_str()) && host != Some(origin_authority))
        || (request.method() == Method::POST
            && headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(origin.as_str()))
    {
        return error(
            StatusCode::FORBIDDEN,
            "Das OBS-Dock erwartet einen lokalen Aufruf.",
        )
        .into_response();
    }
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'",
    ));
    response
}

async fn snapshot(State(state): State<OverlayState>) -> Result<Json<Value>, DockError> {
    let settings = state
        .settings
        .load()
        .await
        .map_err(|err| error(StatusCode::INTERNAL_SERVER_ERROR, err))?;
    let canvases: Vec<_> = settings
        .overlay
        .canvases
        .iter()
        .map(|canvas| json!({"id":canvas.id,"name":canvas.name}))
        .collect();
    let scene = match obs_provider(&state) {
        Some(obs) => obs.program_scene().await,
        None => Err("OBS ist nicht verbunden.".into()),
    };
    let (scene, obs_error) = match scene {
        Ok(scene) => (Some(scene), None),
        Err(error) => (None, Some(error)),
    };
    Ok(Json(
        json!({"canvases":canvases,"scene":scene,"obsError":obs_error}),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AddSource {
    canvas_id: String,
    scene: String,
}

async fn add_source(
    State(state): State<OverlayState>,
    Json(request): Json<AddSource>,
) -> Result<Json<Value>, DockError> {
    let mut settings = state
        .settings
        .load()
        .await
        .map_err(|err| error(StatusCode::INTERNAL_SERVER_ERROR, err))?;
    settings.overlay.web_server_port = state.port;
    let canvas = settings
        .overlay
        .canvases
        .iter()
        .find(|canvas| canvas.id == request.canvas_id)
        .ok_or_else(|| error(StatusCode::NOT_FOUND, "Dieses Canvas existiert nicht mehr."))?;
    let source = OverlayLayoutStore::new(&state.paths.overlay_layouts)
        .browser_source(canvas, settings.overlay.view_url(&canvas.id))
        .await
        .map_err(|err| error(StatusCode::UNPROCESSABLE_ENTITY, err))?;
    let obs = obs_provider(&state)
        .ok_or_else(|| error(StatusCode::SERVICE_UNAVAILABLE, "OBS ist nicht verbunden."))?;
    obs.add_to_program_scene(request.scene, source)
        .await
        .map(Json)
        .map_err(|err| {
            let status = match err {
                ObsDockError::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
                ObsDockError::SceneChanged => StatusCode::CONFLICT,
                ObsDockError::Source(_) => StatusCode::BAD_GATEWAY,
            };
            error(status, err)
        })
}

fn obs_provider(state: &OverlayState) -> Option<Arc<dyn ObsOverlayProvider>> {
    state.hub.obs.read().unwrap().clone()
}

fn error(status: StatusCode, message: impl ToString) -> DockError {
    (status, Json(json!({"error":message.to_string()})))
}
