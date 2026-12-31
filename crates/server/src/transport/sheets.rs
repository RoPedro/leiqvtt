//! Character sheets (protocol `sheet` module): under `/campaigns/{campaign_id}`,
//! `documents/{id}/sheet` (read, edit), `documents/{id}/sheet/rolls`, and the sheet's
//! attacks and spells under `documents/{id}/sheet/actions`, its class under `…/class`,
//! its race under `…/race`, its background under `…/background` and its features under `…/features`.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use leiqvtt_protocol::{
    RollResult, SetSheetBackgroundRequest, SetSheetClassRequest, SetSheetRaceRequest, Sheet,
    SheetActionCard, SheetActionDefinition, SheetActionDraftRequest, SheetActionRollRequest,
    SheetFeatureRef, SheetFeatureText, SheetFeatures, SheetRollRequest, UpdateSheetFeatureRequest,
    UpdateSheetRequest,
};

use super::auth::{Auth, who};
use super::error::ApiFailure;
use crate::AppState;
use crate::sheet_actions;
use crate::sheet_background;
use crate::sheet_features;
use crate::sheet_race;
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
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/actions",
            post(create_action),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/actions/draft",
            post(draft_action),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/actions/{action_id}",
            put(update_action).delete(delete_action),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/actions/{action_id}/rolls",
            post(roll_action),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/class",
            put(set_class),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/race",
            put(set_race),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/background",
            put(set_background),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/features",
            get(features).patch(update_feature),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/features/text",
            get(feature_text),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/sheet/features/share",
            post(share_feature),
        )
}

impl From<SheetError> for ApiFailure {
    fn from(error: SheetError) -> Self {
        let status = match error {
            SheetError::Document(e) => return e.into(),
            SheetError::Roll(e) => return e.into(),
            SheetError::Chat(e) => return ApiFailure::internal(e),
            SheetError::Corrupt(e) => return ApiFailure::internal(e),
            SheetError::Database(e) => return ApiFailure::internal(e),
            SheetError::NotFound => StatusCode::NOT_FOUND,
            SheetError::Forbidden => StatusCode::FORBIDDEN,
            SheetError::ValueInvalid | SheetError::HitPoints(_) => StatusCode::UNPROCESSABLE_ENTITY,
            SheetError::Busy => StatusCode::CONFLICT,
            SheetError::FeatureNotFound
            | SheetError::ActionNotFound
            | SheetError::RollNotFound
            | SheetError::EntryNotFound => StatusCode::NOT_FOUND,
            SheetError::ActionInvalid(_)
            | SheetError::TooManyActions
            | SheetError::ClassInvalid
            | SheetError::RaceInvalid
            | SheetError::BackgroundInvalid
            | SheetError::FeatureInvalid
            | SheetError::NotActionable => StatusCode::UNPROCESSABLE_ENTITY,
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

async fn create_action(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<SheetActionDefinition>, JsonRejection>,
) -> Result<Json<Sheet>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(definition) = body.map_err(ApiFailure::bad_request)?;
    let sheet = sheet_actions::create(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &definition,
    )
    .await?;
    tracing::debug!("{} added an action to sheet {document_id}", who(&auth.user));
    Ok(Json(sheet))
}

async fn update_action(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id, action_id)): Path<(String, String, String)>,
    body: Result<Json<SheetActionDefinition>, JsonRejection>,
) -> Result<Json<Sheet>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(definition) = body.map_err(ApiFailure::bad_request)?;
    let sheet = sheet_actions::update(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &action_id,
        &definition,
    )
    .await?;
    tracing::debug!(
        "{} edited an action of sheet {document_id}",
        who(&auth.user)
    );
    Ok(Json(sheet))
}

async fn delete_action(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id, action_id)): Path<(String, String, String)>,
) -> Result<Json<Sheet>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let sheet = sheet_actions::delete(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &action_id,
    )
    .await?;
    tracing::debug!(
        "{} deleted an action of sheet {document_id}",
        who(&auth.user)
    );
    Ok(Json(sheet))
}

async fn roll_action(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id, action_id)): Path<(String, String, String)>,
    body: Result<Json<SheetActionRollRequest>, JsonRejection>,
) -> Result<Json<SheetActionCard>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(
        sheet_actions::roll(
            &state.db,
            &state.hub,
            &campaign_id,
            &document_id,
            &auth.user,
            &action_id,
            &request,
        )
        .await?,
    ))
}

async fn draft_action(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, _document_id)): Path<(String, String)>,
    body: Result<Json<SheetActionDraftRequest>, JsonRejection>,
) -> Result<Json<SheetActionDefinition>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(
        sheet_actions::draft(&state.db, &campaign_id, &auth.user, &request).await?,
    ))
}

async fn features(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
) -> Result<Json<SheetFeatures>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    Ok(Json(
        sheet_features::list(&state.db, &campaign_id, &document_id, &auth.user).await?,
    ))
}

async fn set_class(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<SetSheetClassRequest>, JsonRejection>,
) -> Result<Json<SheetFeatures>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let features = sheet_features::set_class(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &request,
    )
    .await?;
    tracing::debug!("{} set the class of sheet {document_id}", who(&auth.user));
    Ok(Json(features))
}

async fn set_race(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<SetSheetRaceRequest>, JsonRejection>,
) -> Result<Json<SheetFeatures>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let features = sheet_race::set(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &request,
    )
    .await?;
    tracing::debug!("{} set the race of sheet {document_id}", who(&auth.user));
    Ok(Json(features))
}

async fn set_background(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<SetSheetBackgroundRequest>, JsonRejection>,
) -> Result<Json<SheetFeatures>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let features = sheet_background::set(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &request,
    )
    .await?;
    tracing::debug!(
        "{} set the background of sheet {document_id}",
        who(&auth.user)
    );
    Ok(Json(features))
}

async fn update_feature(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<UpdateSheetFeatureRequest>, JsonRejection>,
) -> Result<Json<SheetFeatures>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let features = sheet_features::update(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        &request,
    )
    .await?;
    tracing::debug!(
        "{} changed a feature of sheet {document_id}",
        who(&auth.user)
    );
    Ok(Json(features))
}

#[derive(Debug, serde::Deserialize)]
struct FeatureTextQuery {
    kind: String,
    key: String,
    /// The viewer's own "show all editions" choice.
    all_editions: Option<bool>,
}

async fn feature_text(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    Query(query): Query<FeatureTextQuery>,
) -> Result<Json<SheetFeatureText>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let feature = SheetFeatureRef {
        kind: query.kind,
        key: query.key,
    };
    Ok(Json(
        sheet_features::text(
            &state.db,
            &campaign_id,
            &document_id,
            &auth.user,
            &feature,
            query.all_editions,
        )
        .await?,
    ))
}

async fn share_feature(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<SheetFeatureRef>, JsonRejection>,
) -> Result<Json<SheetFeatureText>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(feature) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(
        sheet_features::share(
            &state.db,
            &state.hub,
            &campaign_id,
            &document_id,
            &auth.user,
            &feature,
        )
        .await?,
    ))
}
