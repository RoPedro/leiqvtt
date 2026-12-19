//! Invite links (protocol `invite` module).
//!
//! Using an invite is one transaction: take one use (only while uses remain and the
//! invite hasn't expired), create the player, give them a character sheet, sign them in.
//! If any step fails, the use isn't spent.

use leiqvtt_protocol::{
    CreateInviteRequest, INVITE_USES_MAX, Invite, InviteInfo, RegisterRequest, Session,
};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::accounts::{self, AccountError};
use crate::campaigns::{self, CampaignError};

#[derive(Debug, thiserror::Error)]
pub enum InviteError {
    #[error("the invite doesn't exist, is used up or has expired")]
    Invalid,
    #[error("an invite has 1 to {INVITE_USES_MAX} uses")]
    UsesInvalid,
    #[error("no such invite")]
    NotFound,
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error(transparent)]
    Campaign(#[from] CampaignError),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl InviteError {
    pub fn code(&self) -> &'static str {
        match self {
            InviteError::Invalid => "invite_invalid",
            InviteError::UsesInvalid => "invite_uses_invalid",
            InviteError::NotFound => "invite_not_found",
            InviteError::Account(e) => e.code(),
            InviteError::Campaign(e) => e.code(),
            InviteError::Database(_) => "internal",
        }
    }
}

fn invite_from_row(row: &SqliteRow) -> Result<Invite, sqlx::Error> {
    let total: i64 = row.try_get("uses_total")?;
    let remaining: i64 = row.try_get("uses_remaining")?;
    Ok(Invite {
        id: row.try_get("id")?,
        campaign_id: row.try_get("campaign_id")?,
        uses_total: u32::try_from(total).unwrap_or(0),
        uses_remaining: u32::try_from(remaining).unwrap_or(0),
        created_at: row.try_get("created_at")?,
        expires_at: row.try_get("expires_at")?,
        token: None,
    })
}

pub async fn create(
    pool: &SqlitePool,
    campaign_id: &str,
    request: CreateInviteRequest,
) -> Result<Invite, InviteError> {
    if !(1..=INVITE_USES_MAX).contains(&request.uses) {
        return Err(InviteError::UsesInvalid);
    }
    campaigns::get(pool, campaign_id).await?;
    let token = accounts::new_token();
    let id = uuid::Uuid::now_v7().to_string();
    // The expiry is an absolute time computed now, so downtime doesn't extend it.
    let row = sqlx::query(
        "INSERT INTO invites (id, campaign_id, token_hash, uses_total, uses_remaining,
                              created_at, expires_at)
         VALUES (?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?))
         RETURNING id, campaign_id, uses_total, uses_remaining, created_at, expires_at",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(accounts::token_hash(&token))
    .bind(i64::from(request.uses))
    .bind(i64::from(request.uses))
    .bind(format!("+{} minutes", request.expires_in.minutes()))
    .fetch_one(pool)
    .await?;
    let mut invite = invite_from_row(&row)?;
    invite.token = Some(token);
    Ok(invite)
}

/// Invites of a game that can still be used, newest first.
pub async fn list(pool: &SqlitePool, campaign_id: &str) -> Result<Vec<Invite>, InviteError> {
    campaigns::get(pool, campaign_id).await?;
    let rows = sqlx::query(
        "SELECT id, campaign_id, uses_total, uses_remaining, created_at, expires_at
         FROM invites
         WHERE campaign_id = ? AND uses_remaining > 0
           AND expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         ORDER BY created_at DESC, id DESC",
    )
    .bind(campaign_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(invite_from_row).collect::<Result<_, _>>()?)
}

pub async fn revoke(pool: &SqlitePool, campaign_id: &str, id: &str) -> Result<(), InviteError> {
    let result = sqlx::query("DELETE FROM invites WHERE id = ? AND campaign_id = ?")
        .bind(id)
        .bind(campaign_id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(InviteError::NotFound);
    }
    Ok(())
}

/// Public: the game an invite leads to, if it can still be used.
pub async fn info(pool: &SqlitePool, token: &str) -> Result<InviteInfo, InviteError> {
    let row = sqlx::query(
        "SELECT c.name, i.expires_at FROM invites i JOIN campaigns c ON c.id = i.campaign_id
         WHERE i.token_hash = ? AND i.uses_remaining > 0
           AND i.expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    )
    .bind(accounts::token_hash(token))
    .fetch_optional(pool)
    .await?
    .ok_or(InviteError::Invalid)?;
    Ok(InviteInfo {
        campaign_name: row.try_get("name")?,
        expires_at: row.try_get("expires_at")?,
    })
}

/// Public: registers a player through an invite and signs them in.
pub async fn register(
    pool: &SqlitePool,
    token: &str,
    request: RegisterRequest,
) -> Result<Session, InviteError> {
    // Validate and hash before taking the use, so a typo doesn't burn it.
    let username = accounts::valid_username(&request.username)?;
    let display_name = match request.display_name.as_deref().map(str::trim) {
        Some(name) if !name.is_empty() => accounts::valid_display_name(name)?,
        _ => username.clone(),
    };
    accounts::valid_password(&request.password)?;
    let hash = accounts::hash_password(request.password).await?;

    let mut tx = pool.begin().await?;
    // One statement checks and takes the use, so two people can't share the last one.
    let campaign_id: Option<String> = sqlx::query_scalar(
        "UPDATE invites SET uses_remaining = uses_remaining - 1
         WHERE token_hash = ? AND uses_remaining > 0
           AND expires_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         RETURNING campaign_id",
    )
    .bind(accounts::token_hash(token))
    .fetch_optional(&mut *tx)
    .await?;
    let campaign_id = campaign_id.ok_or(InviteError::Invalid)?;

    let user =
        accounts::insert_user(&mut tx, Some(&campaign_id), &username, &display_name, &hash).await?;
    let actor_id = crate::actors::create_pc(&mut tx, &campaign_id, &user.id, &display_name).await?;
    crate::documents::create_for_pc(&mut tx, &campaign_id, &actor_id, &user.id, &display_name)
        .await?;
    let session = accounts::create_session(&mut tx, user).await?;
    tx.commit().await?;
    Ok(session)
}
