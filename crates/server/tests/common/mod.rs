//! Shared test setup: an app with an admin account signed in.

#![allow(dead_code)]

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderValue, Request, header};
use leiqvtt_protocol::{LoginRequest, LoginResponse};
use leiqvtt_server::{AppState, accounts, router, storage};
use sqlx::SqlitePool;

pub const ADMIN: &str = "mestre";
pub const ADMIN_PASSWORD: &str = "gm-password";

/// An in-memory server with an admin account; also returns the admin's session token.
pub async fn app_with_admin(
    dir: &std::path::Path,
) -> Result<(Router, SqlitePool, String), Box<dyn std::error::Error>> {
    app_with(dir, |_| {}).await
}

/// Likewise, with changes to the state.
pub async fn app_with(
    dir: &std::path::Path,
    change: impl FnOnce(&mut AppState),
) -> Result<(Router, SqlitePool, String), Box<dyn std::error::Error>> {
    let db = storage::open_in_memory().await?;
    accounts::ensure_admin(&db, ADMIN, ADMIN_PASSWORD).await?;
    let LoginResponse::SignedIn(session) = accounts::login(
        &db,
        LoginRequest {
            username: ADMIN.into(),
            password: ADMIN_PASSWORD.into(),
            campaign_id: None,
        },
    )
    .await?
    else {
        return Err("admin login didn't sign in".into());
    };
    let mut state = AppState::new(db.clone(), dir)?;
    change(&mut state);
    let app = router(state);
    Ok((app, db, session.token))
}

/// Sends the admin's token with every request that has no `Authorization` header.
pub fn as_admin(app: Router, token: &str) -> Router {
    let value =
        HeaderValue::from_str(&format!("Bearer {token}")).unwrap_or_else(|_| unreachable!());
    app.layer(axum::middleware::map_request(
        move |mut request: Request<Body>| {
            let value = value.clone();
            async move {
                request
                    .headers_mut()
                    .entry(header::AUTHORIZATION)
                    .or_insert(value);
                request
            }
        },
    ))
}
