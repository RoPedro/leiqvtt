//! `/api/v1/campaigns` routes. Creating, editing and deleting games is for the admin;
//! reading a game, its chat, rolls and sheets is for the admin and the game's players.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    ActorList, Campaign, CampaignList, ChatEntry, ChatHistory, CreateCampaignRequest, RollRequest,
    RollResult, SendChatRequest, UpdateCampaignRequest,
};

use super::auth::who;
use super::auth::{Admin, Auth};
use super::error::ApiFailure;
use crate::AppState;
use crate::actors;
use crate::campaigns::{self, CampaignError};
use crate::chat::{self, ChatError};
use crate::rolls::{self, RollError};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{campaign_id}", get(read).patch(update).delete(remove))
        .route("/{campaign_id}/rolls", post(roll))
        .route("/{campaign_id}/chat", get(chat_history).post(chat_send))
        .route("/{campaign_id}/actors", get(actor_list))
}

impl From<CampaignError> for ApiFailure {
    fn from(error: CampaignError) -> Self {
        let status = match &error {
            CampaignError::NotFound => StatusCode::NOT_FOUND,
            CampaignError::NameRequired
            | CampaignError::NameTooLong
            | CampaignError::DescriptionTooLong
            | CampaignError::RevealSecondsInvalid => StatusCode::UNPROCESSABLE_ENTITY,
            CampaignError::Database(e) => return ApiFailure::internal(e),
        };
        ApiFailure::new(status, error.code(), error.to_string())
    }
}

impl From<ChatError> for ApiFailure {
    fn from(error: ChatError) -> Self {
        match error {
            ChatError::TextInvalid => ApiFailure::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                error.code(),
                error.to_string(),
            ),
            e => ApiFailure::internal(e),
        }
    }
}

impl From<RollError> for ApiFailure {
    fn from(error: RollError) -> Self {
        match error {
            RollError::Campaign(e) => e.into(),
            RollError::Chat(e) => e.into(),
            e => ApiFailure::new(StatusCode::UNPROCESSABLE_ENTITY, e.code(), e.to_string()),
        }
    }
}

/// The admin sees every game; a player sees only their own.
async fn list(State(state): State<AppState>, auth: Auth) -> Result<Json<CampaignList>, ApiFailure> {
    let all = campaigns::list(&state.db).await?;
    Ok(Json(CampaignList {
        campaigns: all
            .into_iter()
            .filter(|c| auth.require_game(&c.id).is_ok())
            .collect(),
    }))
}

async fn create(
    State(state): State<AppState>,
    Admin(admin): Admin,
    body: Result<Json<CreateCampaignRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<Campaign>), ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let game = campaigns::create(&state.db, request).await?;
    tracing::info!(
        "{} created game {:?} ({})",
        who(&admin.user),
        game.name,
        game.id
    );
    Ok((StatusCode::CREATED, Json(game)))
}

async fn read(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
) -> Result<Json<Campaign>, ApiFailure> {
    auth.require_game(&id)?;
    Ok(Json(campaigns::get(&state.db, &id).await?))
}

async fn update(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(id): Path<String>,
    body: Result<Json<UpdateCampaignRequest>, JsonRejection>,
) -> Result<Json<Campaign>, ApiFailure> {
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    let game = campaigns::update(&state.db, &id, request).await?;
    state
        .hub
        .publish(&id, crate::live::LiveEvent::CampaignChanged);
    tracing::info!("{} edited game {:?} ({id})", who(&admin.user), game.name);
    Ok(Json(game))
}

async fn remove(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiFailure> {
    let name = campaigns::get(&state.db, &id).await?.name;
    campaigns::delete(&state.db, &id).await?;
    tracing::info!(
        "{} deleted game {name:?} ({id}) with its players, invites, sheets and chat",
        who(&admin.user)
    );
    Ok(StatusCode::NO_CONTENT)
}

async fn roll(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
    body: Result<Json<RollRequest>, JsonRejection>,
) -> Result<Json<RollResult>, ApiFailure> {
    auth.require_game(&id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    Ok(Json(
        rolls::roll(&state.db, &state.hub, &id, &auth.user, &request).await?,
    ))
}

async fn chat_history(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
) -> Result<Json<ChatHistory>, ApiFailure> {
    auth.require_game(&id)?;
    campaigns::get(&state.db, &id).await?;
    Ok(Json(ChatHistory {
        entries: chat::history(&state.db, &id, &auth.user).await?,
    }))
}

async fn chat_send(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
    body: Result<Json<SendChatRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<ChatEntry>), ApiFailure> {
    auth.require_game(&id)?;
    let Json(request) = body.map_err(ApiFailure::bad_request)?;
    campaigns::get(&state.db, &id).await?;
    Ok((
        StatusCode::CREATED,
        Json(chat::send_message(&state.db, &state.hub, &id, &auth.user, &request.text).await?),
    ))
}

async fn actor_list(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
) -> Result<Json<ActorList>, ApiFailure> {
    auth.require_game(&id)?;
    campaigns::get(&state.db, &id).await?;
    Ok(Json(ActorList {
        actors: actors::list(&state.db, &id)
            .await
            .map_err(ApiFailure::internal)?,
    }))
}
