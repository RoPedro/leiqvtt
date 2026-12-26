//! `/api/v1/campaigns` routes. Creating, editing and deleting games is for the admin;
//! reading a game, its chat, rolls and sheets is for the admin and the game's players.

use axum::extract::Query;
use axum::extract::rejection::JsonRejection;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use leiqvtt_protocol::{
    ActorList, COMPENDIUM_PAGE_MAX, Campaign, CampaignList, ChatEntry, ChatHistory,
    CompendiumEntry, CompendiumRaceList, CompendiumSearch, CreateCampaignRequest, PlayerList,
    RollRequest, RollResult, SendChatRequest, UpdateCampaignRequest,
};

use super::auth::who;
use super::auth::{Admin, Auth};
use super::error::ApiFailure;
use crate::AppState;
use crate::accounts;
use crate::actors;
use crate::campaigns::{self, CampaignError};
use crate::chat::{self, ChatError};
use crate::compendium::browse::{self, Viewer};
use crate::rolls::{self, RollError};
use crate::sheet_race;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{campaign_id}", get(read).patch(update).delete(remove))
        .route("/{campaign_id}/rolls", post(roll))
        .route("/{campaign_id}/chat", get(chat_history).post(chat_send))
        .route("/{campaign_id}/actors", get(actor_list))
        .route("/{campaign_id}/players", get(player_list))
        .route("/{campaign_id}/compendium", get(compendium_search))
        .route("/{campaign_id}/compendium/races", get(compendium_races))
        .route(
            "/{campaign_id}/compendium/{kind}/{key}",
            get(compendium_read),
        )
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

async fn player_list(
    State(state): State<AppState>,
    Admin(_): Admin,
    Path(id): Path<String>,
) -> Result<Json<PlayerList>, ApiFailure> {
    campaigns::get(&state.db, &id).await?;
    Ok(Json(PlayerList {
        players: accounts::players(&state.db, &id)
            .await
            .map_err(ApiFailure::internal)?,
    }))
}

#[derive(Debug, serde::Deserialize)]
struct CompendiumQuery {
    q: Option<String>,
    /// Comma-separated kind codes.
    kinds: Option<String>,
    #[serde(default)]
    all_editions: bool,
    #[serde(default)]
    by_book: bool,
    #[serde(default)]
    offset: u32,
    limit: Option<u32>,
}

fn compendium_unavailable(error: sqlx::Error) -> ApiFailure {
    ApiFailure::internal(error)
}

/// The game's compendium, as this account may see it.
async fn compendium_search(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
    query: Result<Query<CompendiumQuery>, QueryRejection>,
) -> Result<Json<CompendiumSearch>, ApiFailure> {
    auth.require_game(&id)?;
    let Query(query) = query
        .map_err(|e| ApiFailure::new(StatusCode::BAD_REQUEST, "invalid_query", e.body_text()))?;
    let campaign = campaigns::get(&state.db, &id).await?;
    let kinds: Vec<String> = query
        .kinds
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_owned)
        .collect();
    let viewer = Viewer {
        is_gm: auth.is_admin(),
        all_editions: query.all_editions,
    };
    let limit = query.limit.unwrap_or(50).clamp(1, COMPENDIUM_PAGE_MAX);
    let text = query.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let page = browse::search(
        &state.db,
        &campaign,
        viewer,
        browse::Search {
            text,
            kinds: &kinds,
            by_book: query.by_book,
            offset: query.offset,
            limit,
        },
    )
    .await
    .map_err(compendium_unavailable)?;
    Ok(Json(CompendiumSearch {
        entries: page.entries,
        more: page.more,
    }))
}

#[derive(Debug, serde::Deserialize)]
struct CompendiumReadQuery {
    #[serde(default)]
    all_editions: bool,
}

/// The races a sheet of this game can have, each with its subraces.
async fn compendium_races(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<String>,
    query: Result<Query<CompendiumReadQuery>, QueryRejection>,
) -> Result<Json<CompendiumRaceList>, ApiFailure> {
    auth.require_game(&id)?;
    let all_editions = query.map(|Query(q)| q.all_editions).unwrap_or(false);
    let campaign = campaigns::get(&state.db, &id).await?;
    let viewer = Viewer {
        is_gm: auth.is_admin(),
        all_editions,
    };
    sheet_race::options(&state.db, &campaign, viewer)
        .await
        .map(Json)
        .map_err(compendium_unavailable)
}

/// One entry, or `compendium_entry_not_found` when it doesn't exist or is hidden.
async fn compendium_read(
    State(state): State<AppState>,
    auth: Auth,
    Path((id, kind, key)): Path<(String, String, String)>,
    query: Result<Query<CompendiumReadQuery>, QueryRejection>,
) -> Result<Json<CompendiumEntry>, ApiFailure> {
    auth.require_game(&id)?;
    let all_editions = query.map(|Query(q)| q.all_editions).unwrap_or(false);
    let campaign = campaigns::get(&state.db, &id).await?;
    let viewer = Viewer {
        is_gm: auth.is_admin(),
        all_editions,
    };
    browse::read(&state.db, &campaign, viewer, &kind, &key)
        .await
        .map_err(compendium_unavailable)?
        .map(Json)
        .ok_or_else(|| {
            ApiFailure::new(
                StatusCode::NOT_FOUND,
                "compendium_entry_not_found",
                "no such compendium entry in this game",
            )
        })
}
