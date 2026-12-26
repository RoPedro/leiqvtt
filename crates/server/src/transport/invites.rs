//! Invite routes: managing a game's invites (admin) and using one (public).

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    CreateInviteRequest, Invite, InviteInfo, InviteList, RegisterRequest, Session,
};

use super::auth::Admin;
use super::auth::who;
use super::error::ApiFailure;
use crate::AppState;
use crate::invites::{self, InviteError};

/// Mounted under `/api/v1`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/campaigns/{campaign_id}/invites", get(list).post(create))
        .route(
            "/campaigns/{campaign_id}/invites/{invite_id}",
            delete(revoke),
        )
        .route("/invites/{token}", get(info))
        .route("/invites/{token}/register", post(register))
}

impl From<InviteError> for ApiFailure {
    fn from(error: InviteError) -> Self {
        let status = match error {
            InviteError::Invalid | InviteError::NotFound => StatusCode::NOT_FOUND,
            InviteError::UsesInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            InviteError::Account(e) => return e.into(),
            InviteError::Campaign(e) => return e.into(),
            InviteError::Database(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

async fn create(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(campaign_id): Path<String>,
    body: Result<Json<CreateInviteRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<Invite>), ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let invite = invites::create(&state.db, &campaign_id, request).await?;
    tracing::info!(
        "{} created invite {} for game {campaign_id}: {} uses, expires {}",
        who(&admin.user),
        invite.id,
        invite.uses_total,
        invite.expires_at
    );
    Ok((StatusCode::CREATED, Json(invite)))
}

async fn list(
    State(state): State<AppState>,
    _admin: Admin,
    Path(campaign_id): Path<String>,
) -> Result<Json<InviteList>, ApiFailure> {
    Ok(Json(InviteList {
        invites: invites::list(&state.db, &campaign_id).await?,
    }))
}

async fn revoke(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path((campaign_id, invite_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiFailure> {
    invites::revoke(&state.db, &campaign_id, &invite_id).await?;
    tracing::info!(
        "{} revoked invite {invite_id} of game {campaign_id}",
        who(&admin.user)
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn info(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<InviteInfo>, ApiFailure> {
    Ok(Json(invites::info(&state.db, &token).await?))
}

async fn register(
    State(state): State<AppState>,
    Path(token): Path<String>,
    body: Result<Json<RegisterRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<Session>), ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let username = request.username.clone();
    match invites::register(&state.db, &token, request).await {
        Ok(session) => {
            if let Some(campaign_id) = &session.user.campaign_id {
                // The GM's list of who is where gains a player.
                state
                    .hub
                    .publish(campaign_id, crate::live::LiveEvent::ScenesChanged);
            }
            tracing::info!(
                "{} registered through an invite (character sheet created)",
                who(&session.user)
            );
            Ok((StatusCode::CREATED, Json(session)))
        }
        Err(error) => {
            tracing::warn!(
                "invite registration for {username:?} refused: {}",
                error.code()
            );
            Err(error.into())
        }
    }
}
