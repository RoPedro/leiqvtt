//! `/api/v1` routes.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use leiqvtt_protocol::{HealthResponse, HealthStatus, PROTOCOL_VERSION};

use super::error::ApiFailure;
use crate::{AppState, storage};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .nest("/campaigns", super::campaigns::router())
        .nest("/compendium", super::compendium::router())
        .fallback(not_found)
}

async fn health(State(state): State<AppState>) -> Result<Json<HealthResponse>, ApiFailure> {
    let sqlite_version = storage::sqlite_version(&state.db)
        .await
        .map_err(ApiFailure::internal)?;
    Ok(Json(HealthResponse {
        status: HealthStatus::Ok,
        server_version: env!("CARGO_PKG_VERSION").to_owned(),
        protocol_version: PROTOCOL_VERSION,
        sqlite_version,
    }))
}

pub async fn not_found() -> ApiFailure {
    ApiFailure::not_found()
}
