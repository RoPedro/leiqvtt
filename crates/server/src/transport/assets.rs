//! Images (protocol `asset` module, docs/TODO.md §9): the library under
//! `/campaigns/{campaign_id}/assets`, the bytes under `/assets/{asset_id}`.

use axum::body::Bytes;
use axum::extract::rejection::{BytesRejection, QueryRejection};
use axum::extract::{DefaultBodyLimit, FromRequest, Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use leiqvtt_protocol::{ASSET_SIZE_MAX, Asset, AssetList, LIBRARY_ASSET_SIZE_MAX, UserRole};
use serde::Deserialize;

use super::auth::{Admin, Auth, who};
use super::error::ApiFailure;
use crate::AppState;
use crate::assets::{self, AssetError, StoredAsset, Upload};
use crate::{campaigns, documents};

pub fn campaign_router() -> Router<AppState> {
    Router::new()
        .route("/{campaign_id}/assets", get(list).post(upload))
        .route("/{campaign_id}/assets/{asset_id}", delete(remove))
}

pub fn assets_router() -> Router<AppState> {
    Router::new()
        .route("/assets/{asset_id}", get(download))
        .route("/assets/{asset_id}/thumbnail", get(thumbnail))
}

impl From<AssetError> for ApiFailure {
    fn from(error: AssetError) -> Self {
        let status = match &error {
            AssetError::NotFound => StatusCode::NOT_FOUND,
            AssetError::InUse => StatusCode::CONFLICT,
            AssetError::TooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            AssetError::DimensionsTooLarge(_) => StatusCode::UNPROCESSABLE_ENTITY,
            AssetError::UnsupportedType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            AssetError::Io(e) => return ApiFailure::internal(e),
            AssetError::Database(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

async fn list(
    State(state): State<AppState>,
    auth: Auth,
    Path(campaign_id): Path<String>,
) -> Result<Json<AssetList>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    campaigns::get(&state.db, &campaign_id).await?;
    Ok(Json(AssetList {
        assets: assets::library(&state.db, &campaign_id, &auth.user).await?,
    }))
}

#[derive(Deserialize)]
struct UploadQuery {
    #[serde(default)]
    name: String,
    document_id: Option<String>,
}

async fn upload(
    State(state): State<AppState>,
    auth: Auth,
    Path(campaign_id): Path<String>,
    query: Result<Query<UploadQuery>, QueryRejection>,
    mut request: Request,
) -> Result<(StatusCode, Json<Asset>), ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Query(query) = query.map_err(ApiFailure::bad_request)?;
    campaigns::get(&state.db, &campaign_id).await?;
    // Checked before reading the body: what isn't allowed isn't received.
    let size_max = match &query.document_id {
        Some(document_id) => {
            documents::require_editor(&state.db, &campaign_id, document_id, &auth.user).await?;
            ASSET_SIZE_MAX
        }
        None if auth.user.role == UserRole::Admin => LIBRARY_ASSET_SIZE_MAX,
        None => {
            return Err(ApiFailure::new(
                StatusCode::FORBIDDEN,
                "forbidden",
                "players upload images only for their own documents",
            ));
        }
    };
    DefaultBodyLimit::max(size_max).apply(&mut request);
    let bytes =
        Bytes::from_request(request, &state)
            .await
            .map_err(|rejection| match rejection {
                BytesRejection::FailedToBufferBody(_)
                    if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE =>
                {
                    AssetError::TooLarge(size_max).into()
                }
                other => ApiFailure::bad_request(other),
            })?;
    let asset = assets::store(
        &state.db,
        &state.assets_dir,
        Upload {
            campaign_id: &campaign_id,
            owner: &auth.user,
            name: &query.name,
            in_library: query.document_id.is_none(),
            bytes,
        },
    )
    .await?;
    tracing::info!(
        "{} uploaded image {} ({}, {} bytes) to game {campaign_id}",
        who(&auth.user),
        asset.id,
        asset.content_type,
        asset.size_bytes
    );
    Ok((StatusCode::CREATED, Json(asset)))
}

async fn remove(
    State(state): State<AppState>,
    Admin(auth): Admin,
    Path((campaign_id, asset_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    assets::delete(&state.db, &state.assets_dir, &campaign_id, &asset_id).await?;
    tracing::info!(
        "{} deleted image {asset_id} of game {campaign_id}",
        who(&auth.user)
    );
    Ok(StatusCode::NO_CONTENT)
}

/// The asset, if the caller may see it. Outsiders and players who may not get the same
/// answer: no such image.
async fn readable(
    state: &AppState,
    auth: &Auth,
    asset_id: &str,
) -> Result<StoredAsset, ApiFailure> {
    let stored = assets::get(&state.db, asset_id).await?;
    if auth.require_game(&stored.asset.campaign_id).is_err()
        || !assets::may_read(&state.db, &state.grants, &stored, &auth.user).await?
    {
        return Err(AssetError::NotFound.into());
    }
    Ok(stored)
}

fn image(content_type: String, bytes: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            // Asset bytes never change; private: it needs a token.
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable".to_owned(),
            ),
        ],
        bytes,
    )
        .into_response()
}

async fn download(
    State(state): State<AppState>,
    auth: Auth,
    Path(asset_id): Path<String>,
) -> Result<Response, ApiFailure> {
    let stored = readable(&state, &auth, &asset_id).await?;
    let bytes = assets::read(&state.assets_dir, &asset_id).await?;
    Ok(image(stored.asset.content_type, bytes))
}

async fn thumbnail(
    State(state): State<AppState>,
    auth: Auth,
    Path(asset_id): Path<String>,
) -> Result<Response, ApiFailure> {
    readable(&state, &auth, &asset_id).await?;
    let bytes = assets::read_thumbnail(&state.assets_dir, &asset_id).await?;
    Ok(image("image/webp".to_owned(), bytes))
}
