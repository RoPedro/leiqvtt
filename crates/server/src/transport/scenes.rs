//! Scenes of a game (protocol `scene` module, docs/TODO.md §3.4). Changing them is for the
//! GM; players list what they may see and open public scenes.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    CreateSceneRequest, DeleteSceneImagesRequest, MoveToSceneRequest, OrderScenesRequest,
    PlaceImageRequest, Scene, SceneImage, SceneImages, SceneList, UpdateSceneImagesRequest,
    UpdateSceneRequest,
};

use super::auth::{Admin, Auth, who};
use super::error::ApiFailure;
use crate::AppState;
use crate::campaigns;
use crate::scene_images::Editor;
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
        .route("/{campaign_id}/scenes/{scene_id}/undo", post(undo_edit))
        .route(
            "/{campaign_id}/scenes/{scene_id}/images",
            post(place_image).patch(update_images),
        )
        .route(
            "/{campaign_id}/scenes/{scene_id}/images/delete",
            post(remove_images),
        )
}

impl From<SceneError> for ApiFailure {
    fn from(error: SceneError) -> Self {
        let error = match error {
            SceneError::Document(error) => return error.into(),
            SceneError::Asset(error) => return error.into(),
            error => error,
        };
        let status = match &error {
            SceneError::NotFound | SceneError::ImageNotFound => StatusCode::NOT_FOUND,
            SceneError::NameRequired
            | SceneError::NameTooLong
            | SceneError::OrderInvalid
            | SceneError::TargetsInvalid
            | SceneError::GridInvalid
            | SceneError::RectInvalid
            | SceneError::DocumentImageMissing => StatusCode::UNPROCESSABLE_ENTITY,
            SceneError::UndoEmpty
            | SceneError::UndoConflict
            | SceneError::UndoSceneInUse
            | SceneError::ImageLocked
            | SceneError::Full => StatusCode::CONFLICT,
            SceneError::Document(_) | SceneError::Asset(_) => StatusCode::INTERNAL_SERVER_ERROR, // above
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

fn editor<'a>(
    state: &'a AppState,
    admin: &'a Auth,
    campaign_id: &'a str,
    scene_id: &'a str,
) -> Editor<'a> {
    Editor {
        pool: &state.db,
        undo: &state.scene_undo,
        hub: &state.hub,
        campaign_id,
        scene_id,
        gm: &admin.user,
    }
}

async fn place_image(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
    body: Result<Json<PlaceImageRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<SceneImage>), ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let image = editor(&state, &admin, &campaign_id, &scene_id)
        .place(&state.assets_dir, request)
        .await?;
    tracing::info!(
        "{} placed image {} on scene {scene_id}",
        who(&admin.user),
        image.asset_id
    );
    Ok((StatusCode::CREATED, Json(image)))
}

async fn update_images(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
    body: Result<Json<UpdateSceneImagesRequest>, JsonRejection>,
) -> Result<Json<SceneImages>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let images = editor(&state, &admin, &campaign_id, &scene_id)
        .update(request)
        .await?;
    Ok(Json(SceneImages { images }))
}

async fn remove_images(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
    body: Result<Json<DeleteSceneImagesRequest>, JsonRejection>,
) -> Result<StatusCode, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let count = request.image_ids.len();
    editor(&state, &admin, &campaign_id, &scene_id)
        .delete(request)
        .await?;
    tracing::info!(
        "{} removed {count} images from scene {scene_id}",
        who(&admin.user)
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn undo_edit(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, scene_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    editor(&state, &admin, &campaign_id, &scene_id)
        .undo()
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
