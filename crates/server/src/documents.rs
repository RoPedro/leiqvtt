//! Documents (docs/TODO.md §8, protocol `document` module): storage, who sees what, and
//! reveals.
//!
//! [`VISIBLE_TO_PLAYER`] is the single rule for what a player may see; every read for a
//! player goes through it, and every outgoing document is projected with [`project`]
//! (GM notes and reveal targets reach the GM only; AGENTS.md rule 4).
//!
//! Queries are assembled from the constants below with `format!` and marked
//! `AssertSqlSafe`: they contain no user input, which is always bound.

use std::time::Duration;

use leiqvtt_protocol::{
    ActorKind, AssignDocumentRequest, CreateDocumentRequest, DOCUMENT_TEXT_MAX, DOCUMENT_TITLE_MAX,
    Document, DocumentSummary, DocumentVisibility, RevealMode, RevealRequest,
    UpdateDocumentRequest, User, UserRole,
};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::assets::Grants;
use crate::live::{Hub, LiveEvent};

/// SQL condition on `documents d`: visible to the player bound twice after it (their user
/// id for `?`, `?`). Owner, revealed to all, revealed to them, or a PC document (other
/// players' PCs are fully visible, docs/TODO.md §6).
pub const VISIBLE_TO_PLAYER: &str = "(d.owner_id = ?
     OR d.revealed_to_all = 1
     OR EXISTS (SELECT 1 FROM document_reveals r WHERE r.document_id = d.id AND r.user_id = ?)
     OR EXISTS (SELECT 1 FROM actors a WHERE a.id = d.actor_id AND a.kind = 'pc'))";

const COLUMNS: &str = "d.id, d.campaign_id, d.title, d.description, d.gm_notes,
    d.image_asset_id, d.owner_id, u.display_name AS owner_name, d.actor_id, a.kind AS sheet,
    d.revealed_to_all, d.archived, d.version, d.created_at, d.updated_at,
    (SELECT group_concat(r.user_id) FROM document_reveals r WHERE r.document_id = d.id)
        AS revealed_to";

const FROM: &str = "FROM documents d
    LEFT JOIN users u ON u.id = d.owner_id
    LEFT JOIN actors a ON a.id = d.actor_id";

#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error("no such document")]
    NotFound,
    #[error("the title is empty")]
    TitleRequired,
    #[error("titles are at most {DOCUMENT_TITLE_MAX} characters")]
    TitleTooLong,
    #[error("texts are at most {DOCUMENT_TEXT_MAX} characters")]
    TextTooLong,
    #[error("someone else saved this document first")]
    VersionConflict,
    #[error("not allowed")]
    Forbidden,
    #[error("the GM has turned off document creation for players")]
    CreationDisabled,
    #[error("only the GM creates sheets")]
    SheetGmOnly,
    #[error("no such image in this game")]
    AssetNotFound,
    #[error("reveal targets must be players of this game")]
    TargetsInvalid,
    #[error("documents are assigned to players of this game")]
    AssigneeInvalid,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl DocumentError {
    pub fn code(&self) -> &'static str {
        match self {
            DocumentError::NotFound => "document_not_found",
            DocumentError::TitleRequired => "document_title_required",
            DocumentError::TitleTooLong => "document_title_too_long",
            DocumentError::TextTooLong => "document_text_too_long",
            DocumentError::VersionConflict => "document_version_conflict",
            DocumentError::Forbidden => "forbidden",
            DocumentError::CreationDisabled => "document_creation_disabled",
            DocumentError::SheetGmOnly => "document_sheet_gm_only",
            DocumentError::AssetNotFound => "asset_not_found",
            DocumentError::TargetsInvalid => "reveal_targets_invalid",
            DocumentError::AssigneeInvalid => "document_assignee_invalid",
            DocumentError::Database(_) => "internal",
        }
    }
}

fn valid_title(title: &str) -> Result<String, DocumentError> {
    let title = title.trim();
    match title.chars().count() {
        0 => Err(DocumentError::TitleRequired),
        n if n > DOCUMENT_TITLE_MAX => Err(DocumentError::TitleTooLong),
        _ => Ok(title.to_owned()),
    }
}

fn valid_text(text: &str) -> Result<String, DocumentError> {
    if text.chars().count() > DOCUMENT_TEXT_MAX {
        return Err(DocumentError::TextTooLong);
    }
    Ok(text.to_owned())
}

fn is_gm(viewer: &User) -> bool {
    viewer.role == UserRole::Admin
}

/// A row as the GM sees it.
struct Row_ {
    document: Document,
    revealed_to_all: bool,
    revealed_to: Vec<String>,
}

fn from_row(row: &SqliteRow) -> Result<Row_, sqlx::Error> {
    let sheet: Option<String> = row.try_get("sheet")?;
    let revealed_to: Option<String> = row.try_get("revealed_to")?;
    let revealed_to: Vec<String> = revealed_to
        .map(|ids| ids.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let revealed_to_all = row.try_get::<i64, _>("revealed_to_all")? != 0;
    Ok(Row_ {
        document: Document {
            summary: DocumentSummary {
                id: row.try_get("id")?,
                campaign_id: row.try_get("campaign_id")?,
                title: row.try_get("title")?,
                sheet: sheet.map(|kind| {
                    if kind == "npc" {
                        ActorKind::Npc
                    } else {
                        ActorKind::Pc
                    }
                }),
                image_asset_id: row.try_get("image_asset_id")?,
                owner_id: row.try_get("owner_id")?,
                owner_name: row.try_get("owner_name")?,
                visibility: DocumentVisibility::Hidden,
                archived: row.try_get::<i64, _>("archived")? != 0,
                version: row.try_get("version")?,
                updated_at: row.try_get("updated_at")?,
            },
            description: row.try_get("description")?,
            gm_notes: Some(row.try_get("gm_notes")?),
            actor_id: row.try_get("actor_id")?,
            created_at: row.try_get("created_at")?,
        },
        revealed_to_all,
        revealed_to,
    })
}

/// What `viewer` receives: the GM gets everything; others lose GM notes and reveal targets.
fn project(row: Row_, viewer: &User) -> Document {
    let mut document = row.document;
    if is_gm(viewer) {
        // PC documents are always visible to every player (docs/TODO.md §8).
        let pc = document.summary.sheet == Some(ActorKind::Pc);
        document.summary.visibility = if row.revealed_to_all || pc {
            DocumentVisibility::Everyone
        } else if row.revealed_to.is_empty() {
            DocumentVisibility::Hidden
        } else {
            DocumentVisibility::Players {
                user_ids: row.revealed_to,
            }
        };
    } else {
        document.gm_notes = None;
    }
    document
}

/// The documents of a game that `viewer` may see, sorted by title.
pub async fn list(
    pool: &SqlitePool,
    campaign_id: &str,
    viewer: &User,
) -> Result<Vec<DocumentSummary>, DocumentError> {
    let rows = if is_gm(viewer) {
        let query = format!(
            "SELECT {COLUMNS} {FROM} WHERE d.campaign_id = ? ORDER BY d.title COLLATE NOCASE, d.id"
        );
        sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(campaign_id)
            .fetch_all(pool)
            .await?
    } else {
        let query = format!(
            "SELECT {COLUMNS} {FROM} WHERE d.campaign_id = ? AND {VISIBLE_TO_PLAYER}
             ORDER BY d.title COLLATE NOCASE, d.id"
        );
        sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(campaign_id)
            .bind(&viewer.id)
            .bind(&viewer.id)
            .fetch_all(pool)
            .await?
    };
    rows.iter()
        .map(|row| Ok(project(from_row(row)?, viewer).summary))
        .collect()
}

/// A document of `campaign_id` if `viewer` may see it.
pub async fn get(
    pool: &SqlitePool,
    campaign_id: &str,
    id: &str,
    viewer: &User,
) -> Result<Document, DocumentError> {
    let row = if is_gm(viewer) {
        let query = format!("SELECT {COLUMNS} {FROM} WHERE d.id = ? AND d.campaign_id = ?");
        sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(id)
            .bind(campaign_id)
            .fetch_optional(pool)
            .await?
    } else {
        let query = format!(
            "SELECT {COLUMNS} {FROM} WHERE d.id = ? AND d.campaign_id = ? AND {VISIBLE_TO_PLAYER}"
        );
        sqlx::query(sqlx::AssertSqlSafe(query))
            .bind(id)
            .bind(campaign_id)
            .bind(&viewer.id)
            .bind(&viewer.id)
            .fetch_optional(pool)
            .await?
    };
    let row = row.ok_or(DocumentError::NotFound)?;
    Ok(project(from_row(&row)?, viewer))
}

/// A document for a popup the GM sent to `viewer`: visibility was the GM's decision, so
/// it isn't checked; GM notes are still stripped.
pub async fn get_for_popup(
    pool: &SqlitePool,
    id: &str,
    viewer: &User,
) -> Result<Document, DocumentError> {
    let query = format!("SELECT {COLUMNS} {FROM} WHERE d.id = ?");
    let row = sqlx::query(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(DocumentError::NotFound)?;
    Ok(project(from_row(&row)?, viewer))
}

/// The image must be an asset of the same game, and a player's must be their own upload:
/// attaching someone else's would let them see it.
async fn check_asset(
    pool: &SqlitePool,
    campaign_id: &str,
    asset_id: &str,
    editor: &User,
) -> Result<(), DocumentError> {
    let found: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM assets
                        WHERE id = ? AND campaign_id = ? AND (? OR owner_id = ?))",
    )
    .bind(asset_id)
    .bind(campaign_id)
    .bind(is_gm(editor))
    .bind(&editor.id)
    .fetch_one(pool)
    .await?;
    if found {
        Ok(())
    } else {
        Err(DocumentError::AssetNotFound)
    }
}

/// Creates a document owned by its creator. Players need the game's
/// `players_can_create_documents` setting; GM notes are for the GM.
pub async fn create(
    pool: &SqlitePool,
    hub: &Hub,
    campaign: &leiqvtt_protocol::Campaign,
    creator: &User,
    request: CreateDocumentRequest,
) -> Result<Document, DocumentError> {
    if !is_gm(creator) {
        if !campaign.players_can_create_documents {
            return Err(DocumentError::CreationDisabled);
        }
        if request.sheet.is_some() {
            return Err(DocumentError::SheetGmOnly);
        }
        if request.gm_notes.is_some() {
            return Err(DocumentError::Forbidden);
        }
    }
    let title = valid_title(&request.title)?;
    let description = valid_text(request.description.as_deref().unwrap_or(""))?;
    let gm_notes = valid_text(request.gm_notes.as_deref().unwrap_or(""))?;
    if let Some(asset) = &request.image_asset_id {
        check_asset(pool, &campaign.id, asset, creator).await?;
    }
    let id = uuid::Uuid::now_v7().to_string();
    let mut tx = pool.begin().await?;
    let actor_id = match request.sheet {
        Some(kind) => {
            Some(crate::actors::create(&mut tx, &campaign.id, kind, &creator.id, &title).await?)
        }
        None => None,
    };
    sqlx::query(
        "INSERT INTO documents (id, campaign_id, owner_id, actor_id, title, description,
                                gm_notes, image_asset_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(&id)
    .bind(&campaign.id)
    .bind(&creator.id)
    .bind(&actor_id)
    .bind(&title)
    .bind(description)
    .bind(gm_notes)
    .bind(&request.image_asset_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    hub.publish(
        &campaign.id,
        LiveEvent::DocumentChanged {
            document_id: id.clone(),
        },
    );
    get(pool, &campaign.id, &id, creator).await
}

/// The document of a new player's PC sheet (inside the registration transaction).
pub async fn create_for_pc(
    conn: &mut SqliteConnection,
    campaign_id: &str,
    actor_id: &str,
    owner_id: &str,
    title: &str,
) -> Result<String, sqlx::Error> {
    let id = uuid::Uuid::now_v7().to_string();
    sqlx::query(
        "INSERT INTO documents (id, campaign_id, owner_id, actor_id, title, description,
                                gm_notes, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, '', '', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(owner_id)
    .bind(actor_id)
    .bind(title)
    .execute(conn)
    .await?;
    Ok(id)
}

/// Owner and sheet of a document, for permission checks.
struct Ownership {
    owner_id: Option<String>,
    actor_id: Option<String>,
}

async fn ownership(
    pool: &SqlitePool,
    campaign_id: &str,
    id: &str,
) -> Result<Ownership, DocumentError> {
    let row =
        sqlx::query("SELECT owner_id, actor_id FROM documents WHERE id = ? AND campaign_id = ?")
            .bind(id)
            .bind(campaign_id)
            .fetch_optional(pool)
            .await?
            .ok_or(DocumentError::NotFound)?;
    Ok(Ownership {
        owner_id: row.try_get("owner_id")?,
        actor_id: row.try_get("actor_id")?,
    })
}

fn owns(ownership: &Ownership, user: &User) -> bool {
    ownership.owner_id.as_deref() == Some(user.id.as_str())
}

/// The document's ownership, if `editor` may edit it: the GM or its owner.
async fn editable(
    pool: &SqlitePool,
    campaign_id: &str,
    id: &str,
    editor: &User,
) -> Result<Ownership, DocumentError> {
    let ownership = ownership(pool, campaign_id, id).await?;
    if !is_gm(editor) && !owns(&ownership, editor) {
        // Visible but not theirs → forbidden; invisible → not found, so players don't learn
        // whether a document they can't see exists.
        get(pool, campaign_id, id, editor).await?;
        return Err(DocumentError::Forbidden);
    }
    Ok(ownership)
}

/// Refuses whoever may not edit the document (for uploading its image).
pub async fn require_editor(
    pool: &SqlitePool,
    campaign_id: &str,
    id: &str,
    user: &User,
) -> Result<(), DocumentError> {
    editable(pool, campaign_id, id, user).await.map(|_| ())
}

/// Edits a document: the GM, or its owner (who can't touch GM notes). `version` must be
/// the current one.
pub async fn update(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    id: &str,
    editor: &User,
    request: UpdateDocumentRequest,
) -> Result<Document, DocumentError> {
    let ownership = editable(pool, campaign_id, id, editor).await?;
    if !is_gm(editor) && request.gm_notes.is_some() {
        return Err(DocumentError::Forbidden);
    }
    let title = request.title.as_deref().map(valid_title).transpose()?;
    let description = request.description.as_deref().map(valid_text).transpose()?;
    let gm_notes = request.gm_notes.as_deref().map(valid_text).transpose()?;
    if let Some(asset) = &request.image_asset_id {
        check_asset(pool, campaign_id, asset, editor).await?;
    }
    let remove_image = request.image_asset_id.is_none() && request.remove_image == Some(true);

    let mut tx = pool.begin().await?;
    let changed = sqlx::query(
        "UPDATE documents SET
             title = coalesce(?, title),
             description = coalesce(?, description),
             gm_notes = coalesce(?, gm_notes),
             image_asset_id = CASE WHEN ? THEN NULL ELSE coalesce(?, image_asset_id) END,
             version = version + 1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ? AND version = ?",
    )
    .bind(&title)
    .bind(description)
    .bind(gm_notes)
    .bind(remove_image)
    .bind(&request.image_asset_id)
    .bind(id)
    .bind(request.version)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(DocumentError::VersionConflict);
    }
    // A sheet is named after its document.
    if let (Some(title), Some(actor_id)) = (&title, &ownership.actor_id) {
        sqlx::query(
            "UPDATE actors SET name = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?",
        )
        .bind(title)
        .bind(actor_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    hub.publish(
        campaign_id,
        LiveEvent::DocumentChanged {
            document_id: id.to_owned(),
        },
    );
    get(pool, campaign_id, id, editor).await
}

/// Deletes a document and its sheet: the GM, or the owner of a document without a sheet.
pub async fn delete(
    pool: &SqlitePool,
    hub: &Hub,
    campaign: &leiqvtt_protocol::Campaign,
    id: &str,
    user: &User,
) -> Result<Document, DocumentError> {
    let campaign_id = campaign.id.as_str();
    let ownership = ownership(pool, campaign_id, id).await?;
    let document = get(pool, campaign_id, id, user).await?;
    // The GM; or the owner, for a sheet only when the game allows it (Players setting).
    if !is_gm(user)
        && !(owns(&ownership, user)
            && (ownership.actor_id.is_none() || campaign.players_can_delete_sheets))
    {
        return Err(DocumentError::Forbidden);
    }
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM documents WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if let Some(actor_id) = &ownership.actor_id {
        sqlx::query("DELETE FROM actors WHERE id = ?")
            .bind(actor_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    hub.publish(
        campaign_id,
        LiveEvent::DocumentRemoved {
            document_id: id.to_owned(),
        },
    );
    Ok(document)
}

async fn is_player(
    pool: &SqlitePool,
    campaign_id: &str,
    user_id: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users
                        WHERE id = ? AND campaign_id = ? AND role = 'player')",
    )
    .bind(user_id)
    .bind(campaign_id)
    .fetch_one(pool)
    .await
}

/// Checks that every target is a player of the game.
async fn check_targets(
    pool: &SqlitePool,
    campaign_id: &str,
    user_ids: &[String],
) -> Result<(), DocumentError> {
    if user_ids.is_empty() {
        return Err(DocumentError::TargetsInvalid);
    }
    for user_id in user_ids {
        if !is_player(pool, campaign_id, user_id).await? {
            return Err(DocumentError::TargetsInvalid);
        }
    }
    Ok(())
}

/// GM only (the caller checks). Permanent: kept in the targets' Documents tab, and pops
/// up. Temporary: pops up for the game's `temporary_reveal_seconds`, not kept.
pub async fn reveal(
    pool: &SqlitePool,
    hub: &Hub,
    grants: &Grants,
    campaign: &leiqvtt_protocol::Campaign,
    id: &str,
    gm: &User,
    request: RevealRequest,
) -> Result<Document, DocumentError> {
    let document = get(pool, &campaign.id, id, gm).await?;
    if let Some(user_ids) = &request.user_ids {
        check_targets(pool, &campaign.id, user_ids).await?;
    }
    let seconds = match request.mode {
        RevealMode::Permanent => {
            match &request.user_ids {
                None => {
                    sqlx::query("UPDATE documents SET revealed_to_all = 1 WHERE id = ?")
                        .bind(id)
                        .execute(pool)
                        .await?;
                }
                Some(user_ids) => {
                    for user_id in user_ids {
                        sqlx::query(
                            "INSERT OR IGNORE INTO document_reveals (document_id, user_id)
                             VALUES (?, ?)",
                        )
                        .bind(id)
                        .bind(user_id)
                        .execute(pool)
                        .await?;
                    }
                }
            }
            hub.publish(
                &campaign.id,
                LiveEvent::DocumentChanged {
                    document_id: id.to_owned(),
                },
            );
            None
        }
        RevealMode::Temporary => {
            let seconds = campaign.temporary_reveal_seconds;
            if let Some(asset) = &document.summary.image_asset_id {
                // A little longer than the popup, for slow connections.
                grants.grant(
                    asset,
                    request.user_ids.as_deref(),
                    Duration::from_secs(u64::from(seconds) + 30),
                );
            }
            Some(seconds)
        }
    };
    hub.publish(
        &campaign.id,
        LiveEvent::DocumentPopup {
            document_id: id.to_owned(),
            user_ids: request.user_ids,
            seconds,
        },
    );
    get(pool, &campaign.id, id, gm).await
}

/// GM only. Removes every reveal; players who lose access are told by the live events.
/// Archives or unarchives a document: the GM or its owner. Leaves `version` alone so an
/// edit in progress elsewhere still saves.
pub async fn set_archived(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    id: &str,
    user: &User,
    archived: bool,
) -> Result<Document, DocumentError> {
    let ownership = ownership(pool, campaign_id, id).await?;
    get(pool, campaign_id, id, user).await?; // not found if hidden from them
    if !is_gm(user) && !owns(&ownership, user) {
        return Err(DocumentError::Forbidden);
    }
    sqlx::query(
        "UPDATE documents SET archived = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?",
    )
    .bind(i64::from(archived))
    .bind(id)
    .execute(pool)
    .await?;
    hub.publish(
        campaign_id,
        LiveEvent::DocumentChanged {
            document_id: id.to_owned(),
        },
    );
    get(pool, campaign_id, id, user).await
}

/// GM only (the caller checks). Changes who a document and its sheet belong to: a player of
/// the game, or the GM again. A player who loses it, and may not see it otherwise, is told
/// by the live event. Leaves `version` alone, like archiving.
pub async fn assign(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    id: &str,
    gm: &User,
    request: AssignDocumentRequest,
) -> Result<Document, DocumentError> {
    let ownership = ownership(pool, campaign_id, id).await?;
    let owner_id = match request.user_id {
        Some(user_id) => {
            if !is_player(pool, campaign_id, &user_id).await? {
                return Err(DocumentError::AssigneeInvalid);
            }
            user_id
        }
        None => gm.id.clone(),
    };
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE documents SET owner_id = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?",
    )
    .bind(&owner_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if let Some(actor_id) = &ownership.actor_id {
        sqlx::query(
            "UPDATE actors SET owner_id = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?",
        )
        .bind(&owner_id)
        .bind(actor_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    hub.publish(
        campaign_id,
        LiveEvent::DocumentChanged {
            document_id: id.to_owned(),
        },
    );
    if ownership.actor_id.is_some() {
        // Open sheets re-read whether their viewer may edit them.
        hub.publish(
            campaign_id,
            LiveEvent::SheetChanged {
                document_id: id.to_owned(),
            },
        );
    }
    get(pool, campaign_id, id, gm).await
}

pub async fn hide(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    id: &str,
    gm: &User,
) -> Result<Document, DocumentError> {
    get(pool, campaign_id, id, gm).await?;
    sqlx::query("UPDATE documents SET revealed_to_all = 0 WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    sqlx::query("DELETE FROM document_reveals WHERE document_id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    hub.publish(
        campaign_id,
        LiveEvent::DocumentChanged {
            document_id: id.to_owned(),
        },
    );
    get(pool, campaign_id, id, gm).await
}
