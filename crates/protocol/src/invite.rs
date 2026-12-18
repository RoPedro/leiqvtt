//! Invite links for a game (docs/TODO.md §7).
//!
//! - `POST /campaigns/{id}/invites` with [`CreateInviteRequest`] → [`Invite`] with its
//!   `token` (admin; the only time the token is shown)
//! - `GET /campaigns/{id}/invites` → [`InviteList`] of usable invites (admin)
//! - `DELETE /campaigns/{id}/invites/{invite_id}` → 204 (admin)
//! - `GET /invites/{token}` → [`InviteInfo`] (public)
//! - `POST /invites/{token}/register` with [`RegisterRequest`] → [`crate::Session`]
//!   (public): creates a player account in the game, uses up one use, and gives the
//!   player a character sheet.
//!
//! An invite stops working when its uses run out or when it expires. Expiry is a fixed
//! time (created + duration, by the server's clock), so it doesn't move if the server is
//! offline meanwhile. Errors: `invite_invalid` (404: unknown, used up or expired),
//! `invite_uses_invalid` (422), `username_taken` (409), plus the account errors.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most uses for one invite.
pub const INVITE_USES_MAX: u32 = 50;

/// How long an invite stays usable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum InviteExpiry {
    #[serde(rename = "10m")]
    Minutes10,
    #[serde(rename = "1h")]
    Hour1,
    #[serde(rename = "12h")]
    Hours12,
    #[serde(rename = "24h")]
    Hours24,
}

impl InviteExpiry {
    pub fn minutes(self) -> u32 {
        match self {
            InviteExpiry::Minutes10 => 10,
            InviteExpiry::Hour1 => 60,
            InviteExpiry::Hours12 => 12 * 60,
            InviteExpiry::Hours24 => 24 * 60,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateInviteRequest {
    /// 1 to [`INVITE_USES_MAX`].
    pub uses: u32,
    pub expires_in: InviteExpiry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Invite {
    pub id: String,
    pub campaign_id: String,
    pub uses_total: u32,
    pub uses_remaining: u32,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC.
    pub expires_at: String,
    /// The secret part of the link (`/invite/{token}`). Only in the response that creates
    /// the invite: the server keeps a hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InviteList {
    pub invites: Vec<Invite>,
}

/// What someone opening an invite link sees before registering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InviteInfo {
    pub campaign_name: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RegisterRequest {
    pub username: String,
    /// Defaults to the username.
    #[serde(default)]
    #[ts(optional)]
    pub display_name: Option<String>,
    pub password: String,
}
