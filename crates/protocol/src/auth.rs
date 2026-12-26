//! Accounts and sign-in (docs/TODO.md §7).
//!
//! Two kinds of account: one **admin**, who is also the GM of every game and is created
//! from `LEIQVTT_ADMIN_USERNAME` / `LEIQVTT_ADMIN_PASSWORD` on first start, and
//! **players**, each registered through an invite for one specific game. A username is
//! unique within its game, so the same person invited to two games has two accounts.
//!
//! - `POST /auth/login` with [`LoginRequest`] → [`LoginResponse`]
//! - `POST /auth/logout` → 204 (ends the current session)
//! - `GET /me` → [`User`]
//! - `PATCH /me` with [`UpdateProfileRequest`] → [`User`]
//! - `GET /campaigns/{id}/players` → [`PlayerList`]: GM only, sorted by name
//!
//! Every other endpoint except `/health` and the public invite endpoints needs
//! `Authorization: Bearer <token>` (AGENTS.md rule 2). Errors: `unauthenticated` (401),
//! `forbidden` (403), `invalid_credentials` (401), `username_invalid`,
//! `display_name_invalid`, `password_too_short`, `password_too_long` (422),
//! `current_password_wrong` (422).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 32;
pub const DISPLAY_NAME_MAX: usize = 40;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UserRole {
    /// Runs the server and is the GM of every game.
    Admin,
    /// A player in one game.
    Player,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct User {
    pub id: String,
    /// For signing in: letters, digits, `.`, `_`, `-`; case-insensitive.
    pub username: String,
    /// Shown in chat and on sheets.
    pub display_name: String,
    pub role: UserRole,
    /// The player's game; missing for the admin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub campaign_id: Option<String>,
}

/// A player of a game, for choosing one (never the username, which is for signing in).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Player {
    pub id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlayerList {
    pub players: Vec<Player>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    /// Which game, when the same username and password open accounts in several games
    /// (the server answered [`LoginResponse::ChooseGame`]).
    #[serde(default)]
    #[ts(optional)]
    pub campaign_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum LoginResponse {
    SignedIn(Session),
    /// The credentials match accounts in several games: send the request again with one
    /// of these `campaign_id`s.
    ChooseGame {
        games: Vec<GameChoice>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GameChoice {
    pub campaign_id: String,
    pub campaign_name: String,
}

/// A signed-in session. Keep `token` secret; send it as `Authorization: Bearer`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Session {
    pub token: String,
    pub user: User,
    /// RFC 3339 UTC.
    pub expires_at: String,
}

/// Profile changes. Changing the password needs the current one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateProfileRequest {
    #[serde(default)]
    #[ts(optional)]
    pub display_name: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub current_password: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub new_password: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn player_list_round_trip() -> Result<(), serde_json::Error> {
        let list = PlayerList {
            players: vec![Player {
                id: "u".into(),
                display_name: "Ana".into(),
            }],
        };
        let json = json!({"players": [{"id": "u", "display_name": "Ana"}]});
        assert_eq!(serde_json::to_value(&list)?, json);
        assert_eq!(serde_json::from_value::<PlayerList>(json)?, list);
        Ok(())
    }
}
