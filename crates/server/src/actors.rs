//! Character sheets (protocol `actor` module). Only creation and listing so far; the sheet
//! contents arrive with sheets phase 2 (docs/TODO.md §6).

use leiqvtt_protocol::{ActorKind, ActorSummary};
use sqlx::{Row, SqliteConnection, SqlitePool};

/// A player's character sheet, empty for now, named after the player.
pub async fn create_pc(
    conn: &mut SqliteConnection,
    campaign_id: &str,
    owner_id: &str,
    name: &str,
) -> Result<String, sqlx::Error> {
    create(conn, campaign_id, ActorKind::Pc, owner_id, name).await
}

/// An empty sheet of either kind (contents arrive with sheets phase 2).
pub async fn create(
    conn: &mut SqliteConnection,
    campaign_id: &str,
    kind: ActorKind,
    owner_id: &str,
    name: &str,
) -> Result<String, sqlx::Error> {
    let id = uuid::Uuid::now_v7().to_string();
    sqlx::query(
        "INSERT INTO actors (id, campaign_id, kind, owner_id, name, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(match kind {
        ActorKind::Pc => "pc",
        ActorKind::Npc => "npc",
    })
    .bind(owner_id)
    .bind(name)
    .execute(conn)
    .await?;
    Ok(id)
}

pub async fn list(pool: &SqlitePool, campaign_id: &str) -> Result<Vec<ActorSummary>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT a.id, a.campaign_id, a.kind, a.name, a.owner_id, u.display_name AS owner_name
         FROM actors a LEFT JOIN users u ON u.id = a.owner_id
         WHERE a.campaign_id = ? ORDER BY a.created_at, a.id",
    )
    .bind(campaign_id)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            let kind: String = row.try_get("kind")?;
            Ok(ActorSummary {
                id: row.try_get("id")?,
                campaign_id: row.try_get("campaign_id")?,
                kind: if kind == "npc" {
                    ActorKind::Npc
                } else {
                    ActorKind::Pc
                },
                name: row.try_get("name")?,
                owner_id: row.try_get("owner_id")?,
                owner_name: row.try_get("owner_name")?,
            })
        })
        .collect()
}
