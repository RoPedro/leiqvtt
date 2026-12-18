//! Sign-in routes and the extractors that guard every other route.
//!
//! - [`Auth`]: any signed-in user (`Authorization: Bearer <token>`), else 401.
//! - [`Admin`]: the admin only, else 403.
//! - [`Auth::require_game`]: the admin, or a player of that game, else 403.

use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{LoginRequest, LoginResponse, UpdateProfileRequest, User, UserRole};

use super::error::ApiFailure;
use crate::AppState;
use crate::accounts::{self, AccountError};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/me", get(me).patch(update_me))
}

impl From<AccountError> for ApiFailure {
    fn from(error: AccountError) -> Self {
        let status = match &error {
            AccountError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            AccountError::UsernameTaken => StatusCode::CONFLICT,
            AccountError::UsernameInvalid
            | AccountError::DisplayNameInvalid
            | AccountError::PasswordTooShort
            | AccountError::PasswordTooLong
            | AccountError::CurrentPasswordWrong => StatusCode::UNPROCESSABLE_ENTITY,
            AccountError::Hash(e) => return ApiFailure::internal(e),
            AccountError::Database(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

/// The signed-in user making the request.
pub struct Auth {
    pub user: User,
    pub token: String,
}

impl Auth {
    pub fn is_admin(&self) -> bool {
        self.user.role == UserRole::Admin
    }

    /// Only the admin (GM of every game) and the game's own players.
    pub fn require_game(&self, campaign_id: &str) -> Result<(), ApiFailure> {
        if self.is_admin() || self.user.campaign_id.as_deref() == Some(campaign_id) {
            Ok(())
        } else {
            Err(forbidden())
        }
    }
}

fn forbidden() -> ApiFailure {
    ApiFailure::new(
        StatusCode::FORBIDDEN,
        "forbidden",
        "this account can't do that",
    )
}

pub fn unauthenticated() -> ApiFailure {
    ApiFailure::new(
        StatusCode::UNAUTHORIZED,
        "unauthenticated",
        "sign in first (Authorization: Bearer <token>)",
    )
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiFailure;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiFailure> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(unauthenticated)?
            .to_owned();
        let user = accounts::user_for_token(&state.db, &token)
            .await
            .map_err(ApiFailure::internal)?
            .ok_or_else(unauthenticated)?;
        Ok(Auth { user, token })
    }
}

/// The admin making the request.
pub struct Admin(pub Auth);

impl FromRequestParts<AppState> for Admin {
    type Rejection = ApiFailure;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiFailure> {
        let auth = Auth::from_request_parts(parts, state).await?;
        if auth.is_admin() {
            Ok(Admin(auth))
        } else {
            Err(forbidden())
        }
    }
}

async fn login(
    State(state): State<AppState>,
    body: Result<Json<LoginRequest>, JsonRejection>,
) -> Result<Json<LoginResponse>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let username = request.username.clone();
    match accounts::login(&state.db, request).await {
        Ok(LoginResponse::SignedIn(session)) => {
            tracing::info!("{} signed in", who(&session.user));
            Ok(Json(LoginResponse::SignedIn(session)))
        }
        Ok(choose) => {
            tracing::info!("sign-in for {username:?} matches several games: asked which one");
            Ok(Json(choose))
        }
        Err(error) => {
            tracing::warn!("failed sign-in for {username:?}: {}", error.code());
            Err(error.into())
        }
    }
}

async fn logout(State(state): State<AppState>, auth: Auth) -> Result<StatusCode, ApiFailure> {
    accounts::logout(&state.db, &auth.token)
        .await
        .map_err(ApiFailure::internal)?;
    tracing::info!("{} signed out", who(&auth.user));
    Ok(StatusCode::NO_CONTENT)
}

async fn me(auth: Auth) -> Json<User> {
    Json(auth.user)
}

async fn update_me(
    State(state): State<AppState>,
    auth: Auth,
    body: Result<Json<UpdateProfileRequest>, JsonRejection>,
) -> Result<Json<User>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let password = request.new_password.is_some();
    let user = accounts::update_profile(&state.db, &auth.user.id, request).await?;
    if user.display_name != auth.user.display_name {
        tracing::info!(
            "{} changed their display name to {:?}",
            who(&auth.user),
            user.display_name
        );
    }
    if password {
        tracing::info!("{} changed their password", who(&auth.user));
    }
    Ok(Json(user))
}

/// How logs name a user: `"mestre" (admin)` or `"ana" (player, game <id>)`.
pub(super) fn who(user: &User) -> String {
    match &user.campaign_id {
        Some(game) => format!("{:?} (player, game {game})", user.username),
        None => format!("{:?} (admin)", user.username),
    }
}
