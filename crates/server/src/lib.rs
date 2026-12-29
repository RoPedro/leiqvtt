//! leiqvtt server: HTTP/WebSocket API under `/api/v1` plus the embedded web client.
//!
//! Layers (ARCHITECTURE.md §4.2): `transport` → services → `leiqvtt-model` → `storage`.

pub mod accounts;
pub mod actors;
pub mod assets;
pub mod campaigns;
pub mod chat;
pub mod compendium;
pub mod documents;
pub mod invites;
pub mod live;
pub mod rolls;
pub mod scene_images;
pub mod scenes;
pub mod sheet_actions;
pub mod sheet_background;
pub mod sheet_features;
pub mod sheet_hit_points;
pub mod sheet_race;
pub mod sheets;
pub mod storage;
pub mod transport;
pub mod undo;

use axum::Router;
use axum::http::{HeaderName, HeaderValue, header};
use sqlx::SqlitePool;
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

/// Default listen address. 7354 is unassigned at IANA and not a known default of common
/// software (checked 2026-12-16).
pub const DEFAULT_BIND: &str = "0.0.0.0:7354";

/// Shared state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub imports: std::sync::Arc<compendium::imports::Imports>,
    /// Live chat delivery to WebSocket clients.
    pub hub: std::sync::Arc<live::Hub>,
    /// Where uploaded images live (`<data_dir>/assets`).
    pub assets_dir: std::path::PathBuf,
    /// What the GM can undo in the list of scenes and in each scene.
    pub scene_undo: std::sync::Arc<scenes::SceneUndoLog>,
    /// Temporary-reveal access to images.
    pub grants: std::sync::Arc<assets::Grants>,
}

impl AppState {
    /// `data_dir` holds temporary uploads (`<data_dir>/uploads`) and images (`assets/`).
    pub fn new(db: SqlitePool, data_dir: &std::path::Path) -> std::io::Result<Self> {
        Ok(Self {
            db,
            imports: std::sync::Arc::new(compendium::imports::Imports::new(data_dir)?),
            hub: std::sync::Arc::new(live::Hub::default()),
            scene_undo: std::sync::Arc::new(scenes::SceneUndoLog::default()),
            assets_dir: assets::dir(data_dir),
            grants: std::sync::Arc::new(assets::Grants::default()),
        })
    }
}

/// Content Security Policy for everything we serve (ARCHITECTURE.md §6.2).
/// `wasm-unsafe-eval` is needed for the geometry WASM module; `blob:`/`data:` images
/// are needed for canvas textures.
const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; \
    connect-src 'self'; worker-src 'self' blob:; object-src 'none'; \
    base-uri 'none'; frame-ancestors 'none'";

/// Builds the full application router.
pub fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api/v1", transport::api::router())
        .fallback(transport::web::serve)
        .with_state(state)
        .layer(security_header(header::CONTENT_SECURITY_POLICY, CSP))
        .layer(security_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(security_header(header::REFERRER_POLICY, "no-referrer"))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

fn security_header(name: HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}
