//! `GET /api/v1/ws`: the realtime connection (protocol `chat` module).
//!
//! The first client frame must be `hello` with a session token and a game; then the
//! server pushes every new chat entry the user may see ([`crate::chat::visible_to`]).
//! Browsers can't set headers on WebSockets, so the token travels in the frame
//! (AGENTS.md rule 2), never in the URL.

use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use leiqvtt_protocol::{ClientFrame, ServerFrame, User};
use tokio::sync::broadcast::error::RecvError;

use crate::AppState;
use crate::{accounts, chat};

/// Time allowed for the hello frame.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn upgrade(State(state): State<AppState>, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(move |socket| connection(state, socket))
}

async fn send(socket: &mut WebSocket, frame: &ServerFrame) -> bool {
    match serde_json::to_string(frame) {
        Ok(text) => socket.send(Message::Text(text.into())).await.is_ok(),
        Err(_) => false,
    }
}

async fn refuse(mut socket: WebSocket, code: &str) {
    refuse_ref(&mut socket, code).await;
}

async fn refuse_ref(socket: &mut WebSocket, code: &str) {
    send(
        socket,
        &ServerFrame::Error {
            code: code.to_owned(),
        },
    )
    .await;
    let _ = socket.send(Message::Close(None)).await;
}

/// Reads the hello frame and checks the session and the game.
async fn hello(state: &AppState, socket: &mut WebSocket) -> Result<(User, String), &'static str> {
    let message = tokio::time::timeout(HELLO_TIMEOUT, socket.recv())
        .await
        .map_err(|_| "hello_timeout")?;
    let Some(Ok(Message::Text(text))) = message else {
        return Err("hello_expected");
    };
    let Ok(ClientFrame::Hello { token, campaign_id }) = serde_json::from_str(&text) else {
        return Err("hello_expected");
    };
    let user = accounts::user_for_token(&state.db, &token)
        .await
        .ok()
        .flatten()
        .ok_or("unauthenticated")?;
    let member = user.campaign_id.as_deref() == Some(campaign_id.as_str())
        || user.role == leiqvtt_protocol::UserRole::Admin;
    if !member {
        return Err("forbidden");
    }
    crate::campaigns::get(&state.db, &campaign_id)
        .await
        .map_err(|_| "campaign_not_found")?;
    Ok((user, campaign_id))
}

async fn connection(state: AppState, mut socket: WebSocket) {
    let (user, campaign_id) = match hello(&state, &mut socket).await {
        Ok(ok) => ok,
        Err(code) => return refuse(socket, code).await,
    };
    let mut entries = state.hub.subscribe(&campaign_id);
    if !send(&mut socket, &ServerFrame::Welcome { user: user.clone() }).await {
        return;
    }
    tracing::info!("{} joined game {campaign_id}", super::auth::who(&user));
    live(&mut socket, &mut entries, &user).await;
    tracing::info!("{} left game {campaign_id}", super::auth::who(&user));
}

/// Delivers the game's events to one connection until it closes.
async fn live(
    socket: &mut WebSocket,
    entries: &mut tokio::sync::broadcast::Receiver<std::sync::Arc<chat::Delivery>>,
    user: &User,
) {
    loop {
        tokio::select! {
            received = entries.recv() => match received {
                Ok(delivery) => {
                    if chat::visible_to(&delivery, user)
                        && !send(socket, &ServerFrame::Chat { entry: delivery.entry.clone() }).await
                    {
                        return;
                    }
                }
                // Too slow to keep up: the client reloads the history on reconnect.
                Err(RecvError::Lagged(_)) => return refuse_ref(socket, "lagged").await,
                Err(RecvError::Closed) => return,
            },
            incoming = socket.recv() => match incoming {
                // Nothing else is expected from the client yet; pings are answered by axum.
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                Some(Ok(_)) => {}
            },
        }
    }
}
