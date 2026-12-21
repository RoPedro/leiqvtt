//! Character sheets (protocol `sheet` module): under `/campaigns/{campaign_id}`,
//! `documents/{id}/sheet` (read, edit) and `documents/{id}/sheet/rolls`.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{RollResult, Sheet, SheetRollRequest, UpdateSheetRequest};

use super::auth::{Auth, who};
use super::error::ApiFailure;
use crate::AppState;
use crate::sheets::{self, SheetError};

pub fn campaign_router() -> Router<AppState> {
    Router::new()
        .route(
            "/{campaign_id}/documents/{document_id}/sheet",
            get(read).patch(update),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/rolls",
            post(roll),
        )
}

impl From<SheetError> for ApiFailure {
    fn from(error: SheetError) -> Self {
        let status = match error {
            SheetError::Document(e) => return e.into(),
            SheetError::Roll(e) => return e.into(),
            SheetError::Corrupt(e) => return ApiFailure::internal(e),
            SheetError::Database(e) => return ApiFailure::internal(e),
            SheetError::NotFound => StatusCode::NOT_FOUND,
            SheetError::Forbidden => StatusCode::FORBIDDEN,
            SheetError::ValueInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            SheetError::Busy => StatusCode::CONFLICT,
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

async fn read(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
) -> Result<Json<Sheet>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    Ok(Json(
        sheets::get(&state.db, &campaign_id, &document_id, &auth.user).await?,
    ))
}

async fn update(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<UpdateSheetRequest>, JsonRejection>,
) -> Result<Json<Sheet>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let sheet = sheets::update(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &request,
    )
    .await?;
    tracing::debug!(
        "{} edited sheet {:?} ({document_id})",
        who(&auth.user),
        sheet.name
    );
    Ok(Json(sheet))
}

async fn roll(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<SheetRollRequest>, JsonRejection>,
) -> Result<Json<RollResult>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(
        sheets::roll(
            &state.db,
            &state.hub,
            &campaign_id,
            &document_id,
            &auth.user,
            &request,
        )
        .await?,
    ))
}
