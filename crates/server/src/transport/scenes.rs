//! Scenes of a game (protocol `scene` module, docs/TODO.md §3.4). Changing them is for the
//! GM; players list what they may see and open public scenes.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    CreateSceneRequest, MoveToSceneRequest, OrderScenesRequest, Scene, SceneList,
    UpdateSceneRequest,
};

use super::auth::{Admin, Auth, who};
use super::error::ApiFailure;
use crate::AppState;
use crate::campaigns;
use crate::scenes::{self, SceneError};

pub fn campaign_router() -> Router<AppState> {
    Router::new()
        .route("/{campaign_id}/scenes", get(list).post(create))
        .route("/{campaign_id}/scenes/order", post(reorder))
        .route("/{campaign_id}/scenes/undo", post(undo))
        .route(
            "/{campaign_id}/scenes/{scene_id}",
            patch(update).delete(remove),
        )
        .route(
            "/{campaign_id}/scenes/{scene_id}/duplicate",
            post(duplicate),
        )
        .route("/{campaign_id}/scenes/{scene_id}/move", post(move_players))
        .route("/{campaign_id}/scenes/{scene_id}/view", post(view))
}

impl From<SceneError> for ApiFailure {
    fn from(error: SceneError) -> Self {
        let status = match &error {
            SceneError::NotFound => StatusCode::NOT_FOUND,
            SceneError::NameRequired
            | SceneError::NameTooLong
            | SceneError::OrderInvalid
            | SceneError::TargetsInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            SceneError::UndoEmpty | SceneError::UndoConflict => StatusCode::CONFLICT,
            SceneError::Database(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

async fn list(
    State(state): State<AppState>,
    auth: Auth,
    Path(campaign_id): Path<String>,
) -> Result<Json<SceneList>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    campaigns::get(&state.db, &campaign_id).await?;
    Ok(Json(
        scenes::list(&state.db, &state.scene_undo, &campaign_id, &auth.user)
            .await
            .map_err(ApiFailure::internal)?,
    ))
}

async fn create(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(campaign_id): Path<String>,
    body: Result<Json<CreateSceneRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<Scene>), ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    campaigns::get(&state.db, &campaign_id).await?;
    let scene = scenes::create(
        &state.db,
        &state.scene_undo,
        &state.hub,
        &campaign_id,
        &admin.user,
        request,
    )
    .await?;
    tracing::info!(
        "{} created scene {:?} ({}) in game {campaign_id}",
        who(&admin.user),
        scene.name,
        scene.id
    );
    Ok((StatusCode::CREATED, Json(scene)))
}

async fn update(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
    body: Result<Json<UpdateSceneRequest>, JsonRejection>,
) -> Result<Json<Scene>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let scene = scenes::update(
        &state.db,
        &state.scene_undo,
        &state.hub,
        &campaign_id,
        &scene_id,
        &admin.user,
        request,
    )
    .await?;
    tracing::info!(
        "{} changed scene {:?} ({scene_id}), {}",
        who(&admin.user),
        scene.name,
        if scene.public { "public" } else { "private" }
    );
    Ok(Json(scene))
}

async fn remove(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    let scene = scenes::delete(
        &state.db,
        &state.scene_undo,
        &state.hub,
        &campaign_id,
        &scene_id,
        &admin.user,
    )
    .await?;
    tracing::info!(
        "{} deleted scene {:?} ({scene_id})",
        who(&admin.user),
        scene.name
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn duplicate(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
) -> Result<(StatusCode, Json<Scene>), ApiFailure> {
    let copy = scenes::duplicate(
        &state.db,
        &state.scene_undo,
        &state.hub,
        &campaign_id,
        &scene_id,
        &admin.user,
    )
    .await?;
    tracing::info!(
        "{} duplicated scene {scene_id} as {:?} ({})",
        who(&admin.user),
        copy.name,
        copy.id
    );
    Ok((StatusCode::CREATED, Json(copy)))
}

async fn reorder(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(campaign_id): Path<String>,
    body: Result<Json<OrderScenesRequest>, JsonRejection>,
) -> Result<StatusCode, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    scenes::reorder(
        &state.db,
        &state.scene_undo,
        &state.hub,
        &campaign_id,
        &admin.user,
        request,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn undo(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(campaign_id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    scenes::undo(
        &state.db,
        &state.scene_undo,
        &state.hub,
        &campaign_id,
        &admin.user,
    )
    .await?;
    tracing::info!(
        "{} undid a scene change in game {campaign_id}",
        who(&admin.user)
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn move_players(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
    body: Result<Json<MoveToSceneRequest>, JsonRejection>,
) -> Result<StatusCode, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let moved = request.user_ids.as_ref().map_or_else(
        || "everyone".to_owned(),
        |ids| format!("{} players", ids.len()),
    );
    let scene =
        scenes::move_players(&state.db, &state.hub, &campaign_id, &scene_id, request).await?;
    tracing::info!(
        "{} moved {moved} to scene {:?} ({scene_id})",
        who(&admin.user),
        scene.name
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn view(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, scene_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    auth.require_game(&campaign_id)?;
    scenes::open(&state.db, &state.hub, &campaign_id, &scene_id, &auth.user).await?;
    Ok(StatusCode::NO_CONTENT)
}
