//! Documents and images (protocol `document` module, docs/TODO.md §8).
//!
//! Under `/campaigns/{campaign_id}`: `documents` (list, create), `documents/{id}` (read,
//! edit, delete), `documents/{id}/reveal`, `/hide` and `/assign` (GM), `assets` (upload). Plus
//! `GET /assets/{asset_id}` for the image bytes.

use axum::body::Bytes;
use axum::extract::rejection::{BytesRejection, JsonRejection};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    ASSET_SIZE_MAX, Asset, AssignDocumentRequest, CreateDocumentRequest, Document, DocumentList,
    RevealMode, RevealRequest, UpdateDocumentRequest,
};

use super::auth::{Admin, Auth, who};
use super::error::ApiFailure;
use crate::AppState;
use crate::assets::{self, AssetError};
use crate::campaigns;
use crate::documents::{self, DocumentError};

pub fn campaign_router() -> Router<AppState> {
    Router::new()
        .route("/{campaign_id}/documents", get(list).post(create))
        .route(
            "/{campaign_id}/documents/{document_id}",
            get(read).patch(update).delete(remove),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/reveal",
            post(reveal),
        )
        .route("/{campaign_id}/documents/{document_id}/hide", post(hide))
        .route(
            "/{campaign_id}/documents/{document_id}/archive",
            post(archive),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/unarchive",
            post(unarchive),
        )
        .route(
            "/{campaign_id}/documents/{document_id}/assign",
            post(assign),
        )
        .route(
            "/{campaign_id}/assets",
            // Room for the multipart-free raw body plus a little slack.
            post(upload).layer(DefaultBodyLimit::max(ASSET_SIZE_MAX + 1024)),
        )
}

pub fn assets_router() -> Router<AppState> {
    Router::new().route("/assets/{asset_id}", get(download))
}

impl From<DocumentError> for ApiFailure {
    fn from(error: DocumentError) -> Self {
        let status = match &error {
            DocumentError::NotFound | DocumentError::AssetNotFound => StatusCode::NOT_FOUND,
            DocumentError::TitleRequired
            | DocumentError::TitleTooLong
            | DocumentError::TextTooLong
            | DocumentError::TargetsInvalid
            | DocumentError::AssigneeInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            DocumentError::VersionConflict => StatusCode::CONFLICT,
            DocumentError::Forbidden
            | DocumentError::CreationDisabled
            | DocumentError::SheetGmOnly => StatusCode::FORBIDDEN,
            DocumentError::Database(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

impl From<AssetError> for ApiFailure {
    fn from(error: AssetError) -> Self {
        let status = match &error {
            AssetError::NotFound => StatusCode::NOT_FOUND,
            AssetError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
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
) -> Result<Json<DocumentList>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    campaigns::get(&state.db, &campaign_id).await?;
    Ok(Json(DocumentList {
        documents: documents::list(&state.db, &campaign_id, &auth.user).await?,
    }))
}

async fn create(
    State(state): State<AppState>,
    auth: Auth,
    Path(campaign_id): Path<String>,
    body: Result<Json<CreateDocumentRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<Document>), ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let campaign = campaigns::get(&state.db, &campaign_id).await?;
    let document = documents::create(&state.db, &state.hub, &campaign, &auth.user, request).await?;
    tracing::info!(
        "{} created document {:?} ({}) in game {campaign_id}",
        who(&auth.user),
        document.summary.title,
        document.summary.id
    );
    Ok((StatusCode::CREATED, Json(document)))
}

async fn read(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
) -> Result<Json<Document>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    Ok(Json(
        documents::get(&state.db, &campaign_id, &document_id, &auth.user).await?,
    ))
}

async fn update(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<UpdateDocumentRequest>, JsonRejection>,
) -> Result<Json<Document>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let document = documents::update(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        request,
    )
    .await?;
    tracing::debug!(
        "{} edited document {:?} ({document_id})",
        who(&auth.user),
        document.summary.title
    );
    Ok(Json(document))
}

async fn remove(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let campaign = campaigns::get(&state.db, &campaign_id).await?;
    let document =
        documents::delete(&state.db, &state.hub, &campaign, &document_id, &auth.user).await?;
    tracing::info!(
        "{} deleted document {:?} ({document_id}){}",
        who(&auth.user),
        document.summary.title,
        if document.actor_id.is_some() {
            " and its sheet"
        } else {
            ""
        }
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn reveal(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<RevealRequest>, JsonRejection>,
) -> Result<Json<Document>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let campaign = campaigns::get(&state.db, &campaign_id).await?;
    let mode = request.mode;
    let targets = request.user_ids.as_ref().map_or_else(
        || "everyone".to_owned(),
        |ids| format!("{} players", ids.len()),
    );
    let document = documents::reveal(
        &state.db,
        &state.hub,
        &state.grants,
        &campaign,
        &document_id,
        &admin.user,
        request,
    )
    .await?;
    tracing::info!(
        "{} revealed document {:?} ({document_id}) to {targets}{}",
        who(&admin.user),
        document.summary.title,
        match mode {
            RevealMode::Permanent => String::new(),
            RevealMode::Temporary => format!(" for {} seconds", campaign.temporary_reveal_seconds),
        }
    );
    Ok(Json(document))
}

async fn hide(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, document_id)): Path<(String, String)>,
) -> Result<Json<Document>, ApiFailure> {
    let document = documents::hide(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &admin.user,
    )
    .await?;
    tracing::info!(
        "{} hid document {:?} ({document_id}) from the players",
        who(&admin.user),
        document.summary.title
    );
    Ok(Json(document))
}

async fn assign(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, document_id)): Path<(String, String)>,
    body: Result<Json<AssignDocumentRequest>, JsonRejection>,
) -> Result<Json<Document>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let document = documents::assign(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &admin.user,
        request,
    )
    .await?;
    tracing::info!(
        "{} assigned document {:?} ({document_id}) to {:?}",
        who(&admin.user),
        document.summary.title,
        document.summary.owner_name.as_deref().unwrap_or("nobody")
    );
    Ok(Json(document))
}

async fn archive(
    state: State<AppState>,
    auth: Auth,
    path: Path<(String, String)>,
) -> Result<Json<Document>, ApiFailure> {
    set_archived(state, auth, path, true).await
}

async fn unarchive(
    state: State<AppState>,
    auth: Auth,
    path: Path<(String, String)>,
) -> Result<Json<Document>, ApiFailure> {
    set_archived(state, auth, path, false).await
}

async fn set_archived(
    State(state): State<AppState>,
    auth: Auth,
    Path((campaign_id, document_id)): Path<(String, String)>,
    archived: bool,
) -> Result<Json<Document>, ApiFailure> {
    auth.require_game(&campaign_id)?;
    let document = documents::set_archived(
        &state.db,
        &state.hub,
        &campaign_id,
        &document_id,
        &auth.user,
        archived,
    )
    .await?;
    tracing::info!(
        "{} {} document {:?} ({document_id})",
        who(&auth.user),
        if archived { "archived" } else { "unarchived" },
        document.summary.title
    );
    Ok(Json(document))
}

async fn upload(
    State(state): State<AppState>,
    auth: Auth,
    Path(campaign_id): Path<String>,
    body: Result<Bytes, BytesRejection>,
) -> Result<(StatusCode, Json<Asset>), ApiFailure> {
    auth.require_game(&campaign_id)?;
    campaigns::get(&state.db, &campaign_id).await?;
    let bytes = body.map_err(|rejection| match rejection {
        BytesRejection::FailedToBufferBody(_)
            if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE =>
        {
            AssetError::TooLarge.into()
        }
        other => ApiFailure::bad_request(other),
    })?;
    let asset = assets::store(
        &state.db,
        &state.assets_dir,
        &campaign_id,
        &auth.user,
        &bytes,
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

async fn download(
    State(state): State<AppState>,
    auth: Auth,
    Path(asset_id): Path<String>,
) -> Result<Response, ApiFailure> {
    let stored = assets::get(&state.db, &asset_id).await?;
    // Outsiders and players who may not see it get the same answer: no such image.
    if auth.require_game(&stored.asset.campaign_id).is_err()
        || !assets::may_read(&state.db, &state.grants, &stored, &auth.user).await?
    {
        return Err(AssetError::NotFound.into());
    }
    let bytes = assets::read(&state.assets_dir, &asset_id).await?;
    Ok((
        [
            (header::CONTENT_TYPE, stored.asset.content_type),
            // Asset bytes never change; private: it needs a token.
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable".to_owned(),
            ),
        ],
        bytes,
    )
        .into_response())
}
