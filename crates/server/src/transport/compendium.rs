//! `/api/v1/compendium` routes: chunked ZIP upload, background import, imported sources.
//! The flow is documented on `leiqvtt_protocol::compendium`.
//!
//! Admin only: the admin manages the server's rules content.

use axum::body::Bytes;
use axum::extract::rejection::{BytesRejection, JsonRejection, QueryRejection};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    CompendiumSource, CompendiumSourceList, CreateUploadRequest, ImportJob, StartImportRequest,
    UploadStatus,
};
use serde::Deserialize;

use super::auth::Admin;
use super::auth::who;
use super::error::ApiFailure;
use crate::AppState;
use crate::compendium::imports::{CHUNK_SIZE_MAX, ImportError};
use crate::compendium::store;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/uploads", post(create_upload))
        .route(
            "/uploads/{upload_id}",
            get(upload_status)
                .put(write_chunk)
                .delete(cancel_upload)
                .layer(DefaultBodyLimit::max(CHUNK_SIZE_MAX as usize)),
        )
        .route("/uploads/{upload_id}/import", post(start_import))
        .route("/imports/{job_id}", get(import_job))
        .route("/sources", get(list_sources))
        .route("/sources/{source_id}", axum::routing::delete(remove_source))
}

impl From<ImportError> for ApiFailure {
    fn from(error: ImportError) -> Self {
        let status = match &error {
            ImportError::UploadNotFound | ImportError::JobNotFound => StatusCode::NOT_FOUND,
            ImportError::UploadTooLarge | ImportError::ChunkTooLarge => {
                StatusCode::PAYLOAD_TOO_LARGE
            }
            ImportError::OffsetMismatch { .. }
            | ImportError::Incomplete
            | ImportError::Busy
            | ImportError::TooManyUploads => StatusCode::CONFLICT,
            ImportError::NotZipName
            | ImportError::ChunkPastEnd
            | ImportError::InvalidZip(_)
            | ImportError::NotFiveTools => StatusCode::UNPROCESSABLE_ENTITY,
            ImportError::Io(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

async fn create_upload(
    State(state): State<AppState>,
    _admin: Admin,
    body: Result<Json<CreateUploadRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<UploadStatus>), ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let status = state
        .imports
        .create_upload(&request.file_name, request.size_bytes)?;
    Ok((StatusCode::CREATED, Json(status)))
}

async fn upload_status(
    State(state): State<AppState>,
    _admin: Admin,
    Path(upload_id): Path<String>,
) -> Result<Json<UploadStatus>, ApiFailure> {
    Ok(Json(state.imports.upload_status(&upload_id).await?))
}

#[derive(Debug, Deserialize)]
struct ChunkQuery {
    offset: u64,
}

async fn write_chunk(
    State(state): State<AppState>,
    _admin: Admin,
    Path(upload_id): Path<String>,
    query: Result<Query<ChunkQuery>, QueryRejection>,
    body: Result<Bytes, BytesRejection>,
) -> Result<Json<UploadStatus>, ApiFailure> {
    let Query(query) = query.map_err(ApiFailure::bad_request)?;
    let bytes = body.map_err(|rejection| match rejection {
        BytesRejection::FailedToBufferBody(_)
            if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE =>
        {
            ImportError::ChunkTooLarge.into()
        }
        other => ApiFailure::bad_request(other),
    })?;
    Ok(Json(
        state
            .imports
            .write_chunk(&upload_id, query.offset, &bytes)
            .await?,
    ))
}

async fn cancel_upload(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(upload_id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    state.imports.cancel_upload(&upload_id).await?;
    tracing::info!("{} cancelled upload {upload_id}", who(&admin.user));
    Ok(StatusCode::NO_CONTENT)
}

async fn start_import(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(upload_id): Path<String>,
    body: Result<Json<StartImportRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<ImportJob>), ApiFailure> {
    // An empty body means "import everything".
    let request = match body {
        Ok(Json(request)) => request,
        Err(JsonRejection::MissingJsonContentType(_)) => StartImportRequest::default(),
        Err(other) => return Err(ApiFailure::bad_request(other)),
    };
    let job = state
        .imports
        .start_import(&upload_id, request.sources, state.db.clone())
        .await?;
    tracing::info!(
        "{} started compendium import {}",
        who(&admin.user),
        job.job_id
    );
    Ok((StatusCode::ACCEPTED, Json(job)))
}

async fn import_job(
    State(state): State<AppState>,
    _admin: Admin,
    Path(job_id): Path<String>,
) -> Result<Json<ImportJob>, ApiFailure> {
    Ok(Json(state.imports.job(&job_id)?))
}

async fn list_sources(
    State(state): State<AppState>,
    _admin: Admin,
) -> Result<Json<CompendiumSourceList>, ApiFailure> {
    let rows = store::list_sources(&state.db)
        .await
        .map_err(ApiFailure::internal)?;
    Ok(Json(CompendiumSourceList {
        sources: rows
            .into_iter()
            .map(|row| CompendiumSource {
                id: row.id,
                name: row.name,
                group: row.group,
                entries: u64::try_from(row.entries).unwrap_or(0),
                imported_at: row.imported_at,
            })
            .collect(),
    }))
}

async fn remove_source(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(source_id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    if store::remove_source(&state.db, &source_id)
        .await
        .map_err(ApiFailure::internal)?
    {
        tracing::info!("{} removed compendium source {source_id}", who(&admin.user));
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiFailure::new(
            StatusCode::NOT_FOUND,
            "source_not_found",
            format!("no imported source {source_id}"),
        ))
    }
}
