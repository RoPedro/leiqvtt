use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use leiqvtt_protocol::ApiError;

/// An API error response: a status code plus the protocol's error body.
#[derive(Debug)]
pub struct ApiFailure {
    pub status: StatusCode,
    pub body: ApiError,
}

impl ApiFailure {
    pub fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            body: ApiError::new("not_found", "no such API endpoint"),
        }
    }

    pub fn internal(err: impl std::fmt::Display) -> Self {
        tracing::error!("internal error: {err}");
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            body: ApiError::new("internal", "internal server error"),
        }
    }
}

impl IntoResponse for ApiFailure {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}
