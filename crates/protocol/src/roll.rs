//! Dice rolls: `POST /api/v1/campaigns/{id}/rolls`, or `POST /api/v1/rolls` outside a
//! game (the layout mockup, quick tests).
//!
//! The server rolls (ARCHITECTURE.md §6: dice are rolled on the server), so a client can't
//! pick its own results. The modifier is added to **each die**: 3d6 with +2 is
//! (d6 + 2) + (d6 + 2) + (d6 + 2).
//!
//! Errors: `campaign_not_found` (404); `roll_count_invalid`, `roll_sides_invalid`,
//! `roll_modifier_invalid` (422).
//!
//! Rolls are not stored or broadcast yet: that comes with chat and the WebSocket (M3),
//! where `visibility` decides who receives the roll. Until then only the roller sees it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most dice in one roll.
pub const ROLL_COUNT_MAX: u32 = 100;
/// Most sides on a die.
pub const ROLL_SIDES_MAX: u32 = 1000;
/// Largest modifier, either way (−100 to +100).
pub const ROLL_MODIFIER_MAX: i32 = 100;

/// Who sees a roll.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum RollVisibility {
    /// Everyone at the table.
    #[default]
    #[serde(rename = "public")]
    Public,
    /// The roller and the GM.
    #[serde(rename = "gm")]
    Gm,
    /// Only the roller ("hidden roll").
    #[serde(rename = "self")]
    SelfOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RollRequest {
    /// Number of dice, 1 to [`ROLL_COUNT_MAX`].
    pub count: u32,
    /// Sides per die, 2 to [`ROLL_SIDES_MAX`].
    pub sides: u32,
    /// Added to each die. 0 when missing.
    #[serde(default)]
    #[ts(optional)]
    pub modifier: Option<i32>,
    #[serde(default)]
    #[ts(optional)]
    pub visibility: Option<RollVisibility>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RollResult {
    /// UUIDv7 (time-ordered).
    pub id: String,
    /// The game rolled in; missing for rolls outside a game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub campaign_id: Option<String>,
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
    pub visibility: RollVisibility,
    /// Each die's face, in the order rolled (without the modifier).
    pub dice: Vec<u32>,
    /// Σ (die + modifier).
    #[ts(type = "number")]
    pub total: i64,
    /// What it was for, when rolled from a sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<crate::RollLabel>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roll_json_round_trip() -> Result<(), serde_json::Error> {
        let request: RollRequest = serde_json::from_value(json!({"count": 2, "sides": 20}))?;
        assert_eq!((request.modifier, request.visibility), (None, None));
        let request: RollRequest = serde_json::from_value(
            json!({"count": 1, "sides": 6, "modifier": -1, "visibility": "self"}),
        )?;
        assert_eq!(request.visibility, Some(RollVisibility::SelfOnly));

        let result = RollResult {
            id: "0190abcd-0000-7000-8000-000000000000".into(),
            campaign_id: Some("0190abcd-0000-7000-8000-000000000001".into()),
            count: 2,
            sides: 6,
            modifier: 1,
            visibility: RollVisibility::Gm,
            dice: vec![3, 6],
            total: 11,
            label: None,
        };
        let value = serde_json::to_value(&result)?;
        assert_eq!(value["visibility"], "gm");
        assert_eq!(serde_json::from_value::<RollResult>(value)?, result);
        Ok(())
    }
}
