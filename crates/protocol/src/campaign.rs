//! Campaigns ("games" in the GUI): `/api/v1/campaigns`.
//!
//! - `GET /campaigns` → [`CampaignList`] (newest first)
//! - `POST /campaigns` with [`CreateCampaignRequest`] → [`Campaign`] (201)
//! - `GET /campaigns/{id}` → [`Campaign`]
//! - `PATCH /campaigns/{id}` with [`UpdateCampaignRequest`] → [`Campaign`]
//! - `DELETE /campaigns/{id}` → 204
//!
//! Errors: `campaign_not_found` (404); `campaign_name_required`, `campaign_name_too_long`,
//! `campaign_description_too_long` (422). Until accounts exist (M1) there is no owner and
//! no access control.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Longest campaign name, in characters.
pub const CAMPAIGN_NAME_MAX: usize = 80;
/// Longest campaign description, in characters.
pub const CAMPAIGN_DESCRIPTION_MAX: usize = 500;
/// The choices for [`Campaign::temporary_reveal_seconds`].
pub const TEMPORARY_REVEAL_SECONDS: [u32; 5] = [10, 30, 60, 90, 120];
/// Its default.
pub const TEMPORARY_REVEAL_SECONDS_DEFAULT: u32 = 30;

fn default_reveal_seconds() -> u32 {
    TEMPORARY_REVEAL_SECONDS_DEFAULT
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Campaign {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rules_edition: RulesEdition,
    pub distance_unit: DistanceUnit,
    /// GM setting (Players section): players may create documents. Default `false`.
    #[serde(default)]
    pub players_can_create_documents: bool,
    /// GM setting (Players section): players may delete the sheet documents they hold
    /// (their PC). Default `false`. Handouts they created are always theirs to delete.
    #[serde(default)]
    pub players_can_delete_sheets: bool,
    /// GM setting: how long a temporary reveal stays open, one of
    /// [`TEMPORARY_REVEAL_SECONDS`]. Default 30.
    #[serde(default = "default_reveal_seconds")]
    pub temporary_reveal_seconds: u32,
    /// GM setting (Compendium): show every rules edition to everyone, whatever each
    /// person's own choice. Default `false` (each sees the game's edition unless they ask
    /// for all).
    #[serde(default)]
    pub compendium_all_editions: bool,
    /// GM setting (Compendium): show Unearthed Arcana playtest content. Default `false`.
    #[serde(default)]
    pub compendium_show_playtest: bool,
    /// GM setting (Compendium): show content from other franchises ("Universes Beyond",
    /// such as World of Warcraft). Default `false`.
    #[serde(default)]
    pub compendium_show_universes_beyond: bool,
    /// GM setting (Players): players may browse monsters (and legendary groups) in the
    /// compendium. Default `false`: only the GM sees stat blocks.
    #[serde(default)]
    pub players_can_see_monsters: bool,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC.
    pub updated_at: String,
}

/// Which D&D 5e rules the campaign's sheets follow (docs/TODO.md §6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum RulesEdition {
    /// 2014 rules (PHB, MM). The default.
    #[default]
    #[serde(rename = "2014")]
    Dnd5e2014,
    /// 2024 rules (XPHB, XMM).
    #[serde(rename = "2024")]
    Dnd5e2024,
}

/// Unit for distances on the map and on sheets (ARCHITECTURE.md D-15). Values are never
/// converted; this only says how to read them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DistanceUnit {
    #[default]
    Feet,
    Meters,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CampaignList {
    pub campaigns: Vec<Campaign>,
}

/// `POST /api/v1/campaigns`. Missing settings take their defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CreateCampaignRequest {
    pub name: String,
    #[serde(default)]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub rules_edition: Option<RulesEdition>,
    #[serde(default)]
    #[ts(optional)]
    pub distance_unit: Option<DistanceUnit>,
}

/// `PATCH /api/v1/campaigns/{id}`. Only the fields present change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateCampaignRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_edition: Option<RulesEdition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub distance_unit: Option<DistanceUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub players_can_create_documents: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub players_can_delete_sheets: Option<bool>,
    /// One of [`TEMPORARY_REVEAL_SECONDS`], else `campaign_reveal_seconds_invalid` (422).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub temporary_reveal_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub compendium_all_editions: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub compendium_show_playtest: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub compendium_show_universes_beyond: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub players_can_see_monsters: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn campaign_json_round_trip() -> Result<(), serde_json::Error> {
        let campaign = Campaign {
            id: "0190abcd-0000-7000-8000-000000000000".into(),
            name: "Curse of Strahd".into(),
            description: String::new(),
            rules_edition: RulesEdition::Dnd5e2014,
            distance_unit: DistanceUnit::Feet,
            players_can_create_documents: false,
            players_can_delete_sheets: false,
            temporary_reveal_seconds: 30,
            compendium_all_editions: false,
            compendium_show_playtest: false,
            compendium_show_universes_beyond: false,
            players_can_see_monsters: false,
            created_at: "2026-12-17T15:00:00.000Z".into(),
            updated_at: "2026-12-17T15:00:00.000Z".into(),
        };
        let value = serde_json::to_value(&campaign)?;
        assert_eq!(
            (
                value["rules_edition"].clone(),
                value["distance_unit"].clone()
            ),
            (json!("2014"), json!("feet"))
        );
        assert_eq!(serde_json::from_value::<Campaign>(value)?, campaign);

        let create: CreateCampaignRequest = serde_json::from_value(json!({"name": "A"}))?;
        assert_eq!((create.description, create.rules_edition), (None, None));
        let update: UpdateCampaignRequest =
            serde_json::from_value(json!({"rules_edition": "2024"}))?;
        assert_eq!(update.rules_edition, Some(RulesEdition::Dnd5e2024));
        assert_eq!(
            serde_json::to_value(&update)?,
            json!({"rules_edition": "2024"})
        );
        Ok(())
    }
}
