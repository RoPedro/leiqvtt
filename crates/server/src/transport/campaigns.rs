//! `/api/v1/campaigns` routes. No authentication yet (M1), like the rest of the API.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    Campaign, CampaignList, CreateCampaignRequest, RollRequest, RollResult, UpdateCampaignRequest,
};

use super::error::ApiFailure;
use crate::AppState;
use crate::campaigns::{self, CampaignError};
use crate::rolls::{self, RollError};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{campaign_id}", get(read).patch(update).delete(remove))
        .route("/{campaign_id}/rolls", post(roll))
}

impl From<CampaignError> for ApiFailure {
    fn from(error: CampaignError) -> Self {
        let status = match &error {
            CampaignError::NotFound => StatusCode::NOT_FOUND,
            CampaignError::NameRequired
            | CampaignError::NameTooLong
            | CampaignError::DescriptionTooLong => StatusCode::UNPROCESSABLE_ENTITY,
            CampaignError::Database(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

impl From<RollError> for ApiFailure {
    fn from(error: RollError) -> Self {
        match error {
            RollError::Campaign(e) => e.into(),
            e => ApiFailure::new(StatusCode::UNPROCESSABLE_ENTITY, e.code(), e.to_string()),
        }
    }
}

async fn list(State(state): State<AppState>) -> Result<Json<CampaignList>, ApiFailure> {
    Ok(Json(CampaignList {
        campaigns: campaigns::list(&state.db).await?,
    }))
}

async fn create(
    State(state): State<AppState>,
    body: Result<Json<CreateCampaignRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<Campaign>), ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok((
        StatusCode::CREATED,
        Json(campaigns::create(&state.db, request).await?),
    ))
}

async fn read(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Campaign>, ApiFailure> {
    Ok(Json(campaigns::get(&state.db, &id).await?))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Result<Json<UpdateCampaignRequest>, JsonRejection>,
) -> Result<Json<Campaign>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(campaigns::update(&state.db, &id, request).await?))
}

async fn remove(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    campaigns::delete(&state.db, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn roll(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Result<Json<RollRequest>, JsonRejection>,
) -> Result<Json<RollResult>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(rolls::roll(&state.db, &id, &request).await?))
}
