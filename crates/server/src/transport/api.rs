//! `/api/v1` routes.

use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{HealthResponse, HealthStatus, PROTOCOL_VERSION, RollRequest, RollResult};

use super::error::ApiFailure;
use crate::{AppState, storage};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/rolls", post(roll))
        .route("/ws", get(super::ws::upgrade))
        .merge(super::auth::router())
        .merge(super::invites::router())
        .merge(super::assets::assets_router())
        .nest(
            "/campaigns",
            super::campaigns::router()
                .merge(super::assets::campaign_router())
                .merge(super::documents::campaign_router())
                .merge(super::scenes::campaign_router())
                .merge(super::sheets::campaign_router()),
        )
        .nest("/compendium", super::compendium::router())
        .fallback(not_found)
}

/// Rolls outside a game (`POST /api/v1/rolls`).
async fn roll(
    _auth: super::auth::Auth,
    body: Result<Json<RollRequest>, JsonRejection>,
) -> Result<Json<RollResult>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(crate::rolls::roll_free(&request)?))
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
