//! `GET /api/v1/ws`: the realtime connection (protocol `chat` module).
//!
//! The first client frame must be `hello` with a session token and a game; then the
//! server pushes what the user may see: chat entries ([`crate::chat::visible_to`]),
//! documents re-read for that user ([`crate::documents`]), reveal popups addressed to
//! them, and game setting changes.
//! Browsers can't set headers on WebSockets, so the token travels in the frame
//! (AGENTS.md rule 2), never in the URL.

use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use leiqvtt_protocol::{ClientFrame, ServerFrame, User};
use tokio::sync::broadcast::error::RecvError;

use crate::AppState;
use crate::live::LiveEvent;
use crate::{accounts, campaigns, chat, documents};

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
    live(&state, &mut socket, &mut entries, &user, &campaign_id).await;
    tracing::info!("{} left game {campaign_id}", super::auth::who(&user));
}

/// Delivers the game's events to one connection until it closes.
async fn live(
    state: &AppState,
    socket: &mut WebSocket,
    events: &mut tokio::sync::broadcast::Receiver<std::sync::Arc<LiveEvent>>,
    user: &User,
    campaign_id: &str,
) {
    loop {
        tokio::select! {
            received = events.recv() => match received {
                Ok(event) => match frame_for(state, &event, user, campaign_id).await {
                    Ok(Some(frame)) => {
                        if !send(socket, &frame).await {
                            return;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        tracing::error!("live event for {}: {error}", super::auth::who(user));
                    }
                },
                // Too slow to keep up: the client reloads everything on reconnect.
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

/// What this user receives for an event, if anything (AGENTS.md rule 4).
async fn frame_for(
    state: &AppState,
    event: &LiveEvent,
    user: &User,
    campaign_id: &str,
) -> Result<Option<ServerFrame>, Box<dyn std::error::Error + Send + Sync>> {
    Ok(match event {
        LiveEvent::Chat(delivery) => chat::visible_to(delivery, user).then(|| ServerFrame::Chat {
            entry: delivery.entry.clone(),
        }),
        LiveEvent::DocumentChanged { document_id } => {
            match documents::get(&state.db, campaign_id, document_id, user).await {
                Ok(document) => Some(ServerFrame::DocumentChanged {
                    document: document.summary,
                }),
                // Hidden from this user (now): drop it if they had it.
                Err(documents::DocumentError::NotFound) => Some(ServerFrame::DocumentRemoved {
                    document_id: document_id.clone(),
                }),
                Err(error) => return Err(error.into()),
            }
        }
        LiveEvent::DocumentRemoved { document_id } => Some(ServerFrame::DocumentRemoved {
            document_id: document_id.clone(),
        }),
        LiveEvent::DocumentPopup {
            document_id,
            user_ids,
            seconds,
        } => {
            let addressed = match user_ids {
                Some(ids) => ids.contains(&user.id),
                // "Everyone" means the players; the GM sent it.
                None => user.role == leiqvtt_protocol::UserRole::Player,
            };
            if !addressed {
                return Ok(None);
            }
            match documents::get_for_popup(&state.db, document_id, user).await {
                Ok(document) => Some(ServerFrame::DocumentPopup {
                    document,
                    seconds: *seconds,
                }),
                Err(documents::DocumentError::NotFound) => None, // deleted meanwhile
                Err(error) => return Err(error.into()),
            }
        }
        LiveEvent::SheetChanged { document_id } => {
            match documents::get(&state.db, campaign_id, document_id, user).await {
                Ok(_) => Some(ServerFrame::SheetChanged {
                    document_id: document_id.clone(),
                }),
                Err(documents::DocumentError::NotFound) => None,
                Err(error) => return Err(error.into()),
            }
        }
        LiveEvent::CampaignChanged => match campaigns::get(&state.db, campaign_id).await {
            Ok(campaign) => Some(ServerFrame::CampaignChanged { campaign }),
            Err(campaigns::CampaignError::NotFound) => None,
            Err(error) => return Err(error.into()),
        },
    })
}
