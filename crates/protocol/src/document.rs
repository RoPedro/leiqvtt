//! Documents (docs/TODO.md §8): handouts, and characters when a sheet is attached.
//!
//! - `GET /campaigns/{id}/documents` → [`DocumentList`] (what the caller may see)
//! - `POST /campaigns/{id}/documents` with [`CreateDocumentRequest`] → [`Document`] (201):
//!   the GM, or a player when the game's `players_can_create_documents` is on (else
//!   `document_creation_disabled`, 403). With `sheet`, GM only (`document_sheet_gm_only`).
//! - `GET /campaigns/{id}/documents/{document_id}` → [`Document`]
//! - `PATCH …/{document_id}` with [`UpdateDocumentRequest`] → [`Document`]: the GM or the
//!   owner; `version` must match or the answer is `document_version_conflict` (409)
//! - `DELETE …/{document_id}` → 204: the GM, or the owner (of a sheet document only
//!   when `players_can_delete_sheets` is on). Deleting a document deletes its sheet.
//! - `POST …/{document_id}/archive` and `…/unarchive` → [`Document`]: the GM or the owner.
//!   Doesn't change `version`, so it never conflicts with an edit in progress.
//! - `POST …/{document_id}/assign` with [`AssignDocumentRequest`] → [`Document`]: GM only.
//!   Changes the owner of the document and its sheet. Doesn't change `version` either.
//! - `POST …/{document_id}/reveal` with [`RevealRequest`] → [`Document`]: GM only
//! - `POST …/{document_id}/hide` → [`Document`]: GM only; removes every reveal
//!
//! Images: `POST /campaigns/{id}/assets` with the raw image as the body (PNG, JPEG or WebP,
//! at most [`ASSET_SIZE_MAX`] bytes) → [`Asset`] (201); `GET /assets/{asset_id}` → the
//! bytes, for members who may see a document using it (or who uploaded it).
//!
//! Who sees a document: the GM; its owner; everyone for PC documents (§6); everyone when
//! revealed to all; the players it was revealed to. `gm_notes` reaches the GM only.
//!
//! Errors: `document_not_found` (404), `document_title_required`,
//! `document_title_too_long`, `document_text_too_long`, `reveal_targets_invalid`,
//! `document_assignee_invalid` (422),
//! `document_version_conflict` (409), `asset_not_found` (404), `asset_too_large` (413),
//! `asset_type_unsupported` (415), `forbidden`, `document_creation_disabled`,
//! `document_sheet_gm_only` (403).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ActorKind;

/// Longest document title, in characters.
pub const DOCUMENT_TITLE_MAX: usize = 120;
/// Longest description or GM notes, in characters.
pub const DOCUMENT_TEXT_MAX: usize = 20_000;
/// Largest image upload, in bytes (10 MB).
pub const ASSET_SIZE_MAX: usize = 10_000_000;

/// A document in a list: no texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DocumentSummary {
    pub id: String,
    pub campaign_id: String,
    pub title: String,
    /// The attached sheet's kind; `None` for a handout.
    pub sheet: Option<ActorKind>,
    pub image_asset_id: Option<String>,
    pub owner_id: Option<String>,
    pub owner_name: Option<String>,
    /// Who it is revealed to. Filled for the GM only (players get `hidden`).
    pub visibility: DocumentVisibility,
    /// Archived documents are listed apart (the Documents tab's Archived group). Set by
    /// the GM or the owner with `…/archive` and `…/unarchive`.
    #[serde(default)]
    pub archived: bool,
    /// Changes on every edit of title, texts or image.
    #[ts(type = "number")]
    pub version: i64,
    /// RFC 3339 UTC.
    pub updated_at: String,
}

/// Who a document is revealed to (the GM and the owner always see it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum DocumentVisibility {
    Hidden,
    Everyone,
    /// Revealed to these players only.
    Players {
        user_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Document {
    #[serde(flatten)]
    #[ts(flatten)]
    pub summary: DocumentSummary,
    /// Markdown (CommonMark + tables). Clients must not render raw HTML.
    pub description: String,
    /// Markdown, GM only: `None` for everyone else.
    pub gm_notes: Option<String>,
    pub actor_id: Option<String>,
    /// RFC 3339 UTC.
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DocumentList {
    pub documents: Vec<DocumentSummary>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateDocumentRequest {
    pub title: String,
    #[serde(default)]
    #[ts(optional)]
    pub description: Option<String>,
    /// GM only.
    #[serde(default)]
    #[ts(optional)]
    pub gm_notes: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub image_asset_id: Option<String>,
    /// Creates the document with an empty sheet of this kind (GM only, else
    /// `document_sheet_gm_only`). The creator holds it.
    #[serde(default)]
    #[ts(optional)]
    pub sheet: Option<ActorKind>,
}

/// Only the fields present change. `version` is the one the edit started from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateDocumentRequest {
    #[ts(type = "number")]
    pub version: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// GM only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gm_notes: Option<String>,
    /// A new image (an asset of this game).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image_asset_id: Option<String>,
    /// Removes the image (ignored when `image_asset_id` is set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remove_image: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RevealMode {
    /// Pops up and stays in the players' Documents tab. Revealing again re-pops it.
    Permanent,
    /// Pops up for the game's `temporary_reveal_seconds`, then closes; not kept.
    Temporary,
}

/// `POST …/reveal`. Without `user_ids`, to every player of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RevealRequest {
    pub mode: RevealMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user_ids: Option<Vec<String>>,
}

/// An uploaded image. Fetch it with `GET /api/v1/assets/{id}` and the bearer token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Asset {
    pub id: String,
    pub campaign_id: String,
    /// `image/png`, `image/jpeg` or `image/webp`, detected from the bytes.
    pub content_type: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub created_at: String,
}

/// `POST …/assign`: who the document (and its sheet) belongs to from now on. The owner sees
/// it and may edit it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AssignDocumentRequest {
    /// A player of the game; missing gives it back to the GM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn assign_request_round_trip() -> Result<(), serde_json::Error> {
        for (request, json) in [
            (AssignDocumentRequest { user_id: None }, json!({})),
            (
                AssignDocumentRequest {
                    user_id: Some("u".into()),
                },
                json!({"user_id": "u"}),
            ),
        ] {
            assert_eq!(serde_json::to_value(&request)?, json);
            assert_eq!(
                serde_json::from_value::<AssignDocumentRequest>(json)?,
                request
            );
        }
        Ok(())
    }

    #[test]
    fn document_json_round_trip() -> Result<(), serde_json::Error> {
        let document = Document {
            summary: DocumentSummary {
                id: "d".into(),
                campaign_id: "c".into(),
                title: "Carta".into(),
                sheet: None,
                image_asset_id: None,
                owner_id: None,
                owner_name: None,
                visibility: DocumentVisibility::Players {
                    user_ids: vec!["u".into()],
                },
                archived: true,
                version: 3,
                updated_at: "2026-12-19T00:00:00.000Z".into(),
            },
            description: "# Olá".into(),
            gm_notes: None,
            actor_id: None,
            created_at: "2026-12-19T00:00:00.000Z".into(),
        };
        let value = serde_json::to_value(&document)?;
        assert_eq!(value["title"], "Carta"); // flattened
        assert_eq!(value["archived"], true);
        assert_eq!(
            value["visibility"],
            json!({"type": "players", "data": {"user_ids": ["u"]}})
        );
        assert_eq!(serde_json::from_value::<Document>(value)?, document);

        let reveal: RevealRequest = serde_json::from_value(json!({"mode": "temporary"}))?;
        assert_eq!(
            (reveal.mode, reveal.user_ids),
            (RevealMode::Temporary, None)
        );
        let update: UpdateDocumentRequest = serde_json::from_value(json!({"version": 1}))?;
        assert_eq!(serde_json::to_value(&update)?, json!({"version": 1}));
        Ok(())
    }
}
