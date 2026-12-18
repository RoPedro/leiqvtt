//! Character sheets ("actors", docs/TODO.md §6). Only the list exists so far; the sheet
//! contents come with phase 2.
//!
//! - `GET /campaigns/{id}/actors` → [`ActorList`]

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActorKind {
    Pc,
    Npc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActorSummary {
    pub id: String,
    pub campaign_id: String,
    pub kind: ActorKind,
    pub name: String,
    /// The player who owns it (PCs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ActorList {
    pub actors: Vec<ActorSummary>,
}
