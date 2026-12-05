use std::{future::Future, pin::Pin};
pub type OverlayFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;
pub type ObsDockFuture<'a> =
    Pin<Box<dyn Future<Output = Result<serde_json::Value, ObsDockError>> + Send + 'a>>;

#[derive(Debug, thiserror::Error)]
pub enum ObsDockError {
    #[error("{0}")]
    Unavailable(String),
    #[error("Die aktive OBS-Programmszene hat gewechselt. Bitte erneut hinzufügen.")]
    SceneChanged,
    #[error("{0}")]
    Source(String),
}

pub trait ObsOverlayProvider: Send + Sync {
    fn video_settings(&self) -> OverlayFuture<'_, serde_json::Value>;
    fn preview(&self) -> OverlayFuture<'_, Vec<u8>>;
    fn program_scene(&self) -> OverlayFuture<'_, String>;
    fn add_to_program_scene(
        &self,
        scene: String,
        source: crate::CanvasBrowserSource,
    ) -> ObsDockFuture<'_>;
}
