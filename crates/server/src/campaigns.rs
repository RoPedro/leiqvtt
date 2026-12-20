//! Campaign storage and validation (`/api/v1/campaigns`, protocol `campaign` module).

use leiqvtt_protocol::{
    CAMPAIGN_DESCRIPTION_MAX, CAMPAIGN_NAME_MAX, Campaign, CreateCampaignRequest, DistanceUnit,
    RulesEdition, TEMPORARY_REVEAL_SECONDS, UpdateCampaignRequest,
};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

/// Why a campaign request was refused. Each maps to a stable API error code.
#[derive(Debug, thiserror::Error)]
pub enum CampaignError {
    #[error("no such campaign")]
    NotFound,
    #[error("the name is empty")]
    NameRequired,
    #[error("the name is longer than {CAMPAIGN_NAME_MAX} characters")]
    NameTooLong,
    #[error("the description is longer than {CAMPAIGN_DESCRIPTION_MAX} characters")]
    DescriptionTooLong,
    #[error("temporary reveals last 10, 30, 60, 90 or 120 seconds")]
    RevealSecondsInvalid,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl CampaignError {
    pub fn code(&self) -> &'static str {
        match self {
            CampaignError::NotFound => "campaign_not_found",
            CampaignError::NameRequired => "campaign_name_required",
            CampaignError::NameTooLong => "campaign_name_too_long",
            CampaignError::DescriptionTooLong => "campaign_description_too_long",
            CampaignError::RevealSecondsInvalid => "campaign_reveal_seconds_invalid",
            CampaignError::Database(_) => "internal",
        }
    }
}

fn valid_name(name: &str) -> Result<String, CampaignError> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err(CampaignError::NameRequired),
        n if n > CAMPAIGN_NAME_MAX => Err(CampaignError::NameTooLong),
        _ => Ok(name.to_owned()),
    }
}

fn valid_description(description: &str) -> Result<String, CampaignError> {
    let description = description.trim();
    if description.chars().count() > CAMPAIGN_DESCRIPTION_MAX {
        return Err(CampaignError::DescriptionTooLong);
    }
    Ok(description.to_owned())
}

fn edition_str(edition: RulesEdition) -> &'static str {
    match edition {
        RulesEdition::Dnd5e2014 => "2014",
        RulesEdition::Dnd5e2024 => "2024",
    }
}

fn unit_str(unit: DistanceUnit) -> &'static str {
    match unit {
        DistanceUnit::Feet => "feet",
        DistanceUnit::Meters => "meters",
    }
}

fn from_row(row: &SqliteRow) -> Result<Campaign, sqlx::Error> {
    let edition: String = row.try_get("rules_edition")?;
    let unit: String = row.try_get("distance_unit")?;
    Ok(Campaign {
        id: row.try_get("id")?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        // The CHECK constraints allow only these values.
        rules_edition: if edition == "2024" {
            RulesEdition::Dnd5e2024
        } else {
            RulesEdition::Dnd5e2014
        },
        distance_unit: if unit == "meters" {
            DistanceUnit::Meters
        } else {
            DistanceUnit::Feet
        },
        players_can_create_documents: row.try_get::<i64, _>("players_can_create_documents")? != 0,
        players_can_delete_sheets: row.try_get::<i64, _>("players_can_delete_sheets")? != 0,
        temporary_reveal_seconds: u32::try_from(row.try_get::<i64, _>("temporary_reveal_seconds")?)
            .unwrap_or(leiqvtt_protocol::TEMPORARY_REVEAL_SECONDS_DEFAULT),
        compendium_all_editions: row.try_get::<i64, _>("compendium_all_editions")? != 0,
        compendium_show_playtest: row.try_get::<i64, _>("compendium_show_playtest")? != 0,
        compendium_show_universes_beyond: row
            .try_get::<i64, _>("compendium_show_universes_beyond")?
            != 0,
        players_can_see_monsters: row.try_get::<i64, _>("players_can_see_monsters")? != 0,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

/// All campaigns, newest first.
pub async fn list(pool: &SqlitePool) -> Result<Vec<Campaign>, CampaignError> {
    let rows = sqlx::query(
        "SELECT id, name, description, rules_edition, distance_unit, players_can_create_documents,
                players_can_delete_sheets, temporary_reveal_seconds, compendium_all_editions,
                compendium_show_playtest, compendium_show_universes_beyond, players_can_see_monsters,
                created_at, updated_at
         FROM campaigns ORDER BY created_at DESC, id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(from_row).collect::<Result<_, _>>()?)
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Campaign, CampaignError> {
    let row = sqlx::query(
        "SELECT id, name, description, rules_edition, distance_unit, players_can_create_documents,
                players_can_delete_sheets, temporary_reveal_seconds, compendium_all_editions,
                compendium_show_playtest, compendium_show_universes_beyond, players_can_see_monsters,
                created_at, updated_at
         FROM campaigns WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(CampaignError::NotFound)?;
    Ok(from_row(&row)?)
}

pub async fn create(
    pool: &SqlitePool,
    request: CreateCampaignRequest,
) -> Result<Campaign, CampaignError> {
    let name = valid_name(&request.name)?;
    let description = valid_description(request.description.as_deref().unwrap_or(""))?;
    let id = uuid::Uuid::now_v7().to_string();
    sqlx::query("INSERT INTO campaigns (id, name, description, rules_edition, distance_unit, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))")
    .bind(&id)
    .bind(name)
    .bind(description)
    .bind(edition_str(request.rules_edition.unwrap_or_default()))
    .bind(unit_str(request.distance_unit.unwrap_or_default()))
    .execute(pool)
    .await?;
    get(pool, &id).await
}

/// Changes the fields present in `request`; an empty request only reads the campaign.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    request: UpdateCampaignRequest,
) -> Result<Campaign, CampaignError> {
    let name = request.name.as_deref().map(valid_name).transpose()?;
    let description = request
        .description
        .as_deref()
        .map(valid_description)
        .transpose()?;
    if let Some(seconds) = request.temporary_reveal_seconds
        && !TEMPORARY_REVEAL_SECONDS.contains(&seconds)
    {
        return Err(CampaignError::RevealSecondsInvalid);
    }
    let result = sqlx::query(
        "UPDATE campaigns SET
             name = coalesce(?, name),
             description = coalesce(?, description),
             rules_edition = coalesce(?, rules_edition),
             distance_unit = coalesce(?, distance_unit),
             players_can_create_documents = coalesce(?, players_can_create_documents),
             players_can_delete_sheets = coalesce(?, players_can_delete_sheets),
             temporary_reveal_seconds = coalesce(?, temporary_reveal_seconds),
             compendium_all_editions = coalesce(?, compendium_all_editions),
             compendium_show_playtest = coalesce(?, compendium_show_playtest),
             compendium_show_universes_beyond = coalesce(?, compendium_show_universes_beyond),
             players_can_see_monsters = coalesce(?, players_can_see_monsters),
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?",
    )
    .bind(name)
    .bind(description)
    .bind(request.rules_edition.map(edition_str))
    .bind(request.distance_unit.map(unit_str))
    .bind(request.players_can_create_documents.map(i64::from))
    .bind(request.players_can_delete_sheets.map(i64::from))
    .bind(request.temporary_reveal_seconds.map(i64::from))
    .bind(request.compendium_all_editions.map(i64::from))
    .bind(request.compendium_show_playtest.map(i64::from))
    .bind(request.compendium_show_universes_beyond.map(i64::from))
    .bind(request.players_can_see_monsters.map(i64::from))
    .bind(id)
    .execute(pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(CampaignError::NotFound);
    }
    get(pool, id).await
}

pub async fn delete(pool: &SqlitePool, id: &str) -> Result<(), CampaignError> {
    let result = sqlx::query("DELETE FROM campaigns WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(CampaignError::NotFound);
    }
    Ok(())
}
