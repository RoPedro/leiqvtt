//! Chat and the realtime connection (docs/TODO.md §7).
//!
//! - `GET /campaigns/{id}/chat` → [`ChatHistory`] (the latest entries the caller may see)
//! - `POST /campaigns/{id}/chat` with [`SendChatRequest`] → [`ChatEntry`]
//! - `POST /campaigns/{id}/rolls` (see [`crate::RollRequest`]) also adds a roll entry.
//! - `GET /ws`: WebSocket. The client's first frame is [`ClientFrame::Hello`]; the server
//!   answers [`ServerFrame::Welcome`] and then pushes [`ServerFrame::Chat`] for every new
//!   entry the user may see.
//!
//! Commands go through REST; the WebSocket only carries events. Every entry is filtered
//! per recipient on the server (AGENTS.md rule 4): a `gm` roll reaches only its roller and
//! the GM, a `self` roll only its roller.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{RollResult, User, UserRole};

/// Longest chat message, in characters.
pub const CHAT_TEXT_MAX: usize = 2000;
/// Entries returned by `GET /campaigns/{id}/chat`.
pub const CHAT_HISTORY_LIMIT: u32 = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatEntry {
    /// UUIDv7 (time-ordered).
    pub id: String,
    pub campaign_id: String,
    pub author: ChatAuthor,
    /// RFC 3339 UTC.
    pub created_at: String,
    pub body: ChatBody,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatAuthor {
    /// Missing if the account was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub user_id: Option<String>,
    /// The name at the time of writing.
    pub display_name: String,
    pub role: UserRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum ChatBody {
    Message {
        text: String,
    },
    Roll {
        roll: RollResult,
    },
    /// An attack or spell rolled from a sheet.
    SheetAction {
        card: crate::SheetActionCard,
    },
    /// A class feature shared from a sheet, with its text.
    SheetFeature {
        shared: crate::SheetFeatureText,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatHistory {
    /// Oldest first.
    pub entries: Vec<ChatEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SendChatRequest {
    /// 1 to [`CHAT_TEXT_MAX`] characters after trimming.
    pub text: String,
}

/// Client → server WebSocket frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum ClientFrame {
    /// Must be the first frame: authenticates and picks the game.
    Hello { token: String, campaign_id: String },
}

/// Server → client WebSocket frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum ServerFrame {
    /// The first frame: who signed in, and the scenes as they are now.
    Welcome {
        user: User,
        scenes: crate::SceneList,
        /// The scene this user is viewing.
        scene: Option<crate::SceneSnapshot>,
    },
    Chat {
        entry: ChatEntry,
    },
    /// A document this user may see was created or changed (also after a reveal).
    DocumentChanged {
        document: crate::DocumentSummary,
    },
    /// A document was deleted, or this user may no longer see it.
    DocumentRemoved {
        document_id: String,
    },
    /// The GM revealed a document: open it. With `seconds`, it is a temporary reveal:
    /// close it after that long, and don't keep it.
    DocumentPopup {
        document: crate::Document,
        seconds: Option<u32>,
    },
    /// A sheet this user may see changed: re-read it if it's open.
    SheetChanged {
        document_id: String,
    },
    /// The game's name or settings changed.
    CampaignChanged {
        campaign: crate::Campaign,
    },
    /// The scenes this user may see, or who is where, changed: replaces the whole list.
    ScenesChanged {
        scenes: crate::SceneList,
    },
    /// This user is now viewing another scene (or none): replaces the viewed scene.
    SceneOpened {
        snapshot: Option<crate::SceneSnapshot>,
    },
    /// A change to the viewed scene, in order. `seq` may skip numbers: changes this user
    /// may not see aren't sent.
    SceneEvent {
        scene_id: String,
        #[ts(type = "number")]
        seq: i64,
        event: crate::SceneEvent,
    },
    /// Whether this user may change the viewed scene (the GM came or left).
    SceneAccess {
        scene_id: String,
        read_only: bool,
    },
    /// What this user can now undo in the viewed scene.
    SceneUndo {
        scene_id: String,
        undo: Option<crate::SceneEdit>,
    },
    /// The connection is about to close (bad hello, session ended…).
    Error {
        code: String,
    },
}
