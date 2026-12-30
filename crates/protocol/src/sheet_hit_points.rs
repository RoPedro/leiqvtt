//! Hit points on a sheet: part of [`crate::Sheet`], changed with
//! [`crate::UpdateSheetRequest`]. The server computes the maximum (class hit die, level,
//! Constitution) and reads what is typed in the boxes, so every client has the same macros.
//!
//! Refused changes answer `sheet_hit_points_invalid` (422).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetHitPoints {
    /// Can be negative.
    pub current: i32,
    /// Missing until the sheet has a class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max: Option<i32>,
    pub temporary: i32,
}

/// What was typed in a hit points box: a new value (`25`), or a change written around the
/// value shown. With 20 showing, `20+5` and `+520` add 5, `20-5` and `-520` take 5.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetHitPointsEntry {
    pub text: String,
    /// The value the box showed when typing started. A change applies to the latest value,
    /// even if someone else changed it since.
    pub shown: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum SheetHitPointsChange {
    /// Adds this many (negative: takes).
    Adjust(i32),
    Enter(SheetHitPointsEntry),
    /// Back to the maximum.
    Reset,
}

/// Death saving throws, 0 to 3 of each. Rolling one ([`crate::SheetCheck::DeathSave`])
/// counts it; regaining hit points clears both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetDeathSaves {
    pub successes: i32,
    pub failures: i32,
}

/// Sets the counts by hand. Out of range: `sheet_value_invalid` (422).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetDeathSavesChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub successes: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub failures: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hit_points_json_round_trip() -> Result<(), serde_json::Error> {
        for (json, change) in [
            (
                json!({"type": "adjust", "data": -1}),
                SheetHitPointsChange::Adjust(-1),
            ),
            (json!({"type": "reset"}), SheetHitPointsChange::Reset),
            (
                json!({"type": "enter", "data": {"text": "20+5", "shown": 20}}),
                SheetHitPointsChange::Enter(SheetHitPointsEntry {
                    text: "20+5".into(),
                    shown: 20,
                }),
            ),
        ] {
            assert_eq!(serde_json::to_value(&change)?, json);
            assert_eq!(
                serde_json::from_value::<SheetHitPointsChange>(json)?,
                change
            );
        }
        let change: SheetDeathSavesChange = serde_json::from_value(json!({"failures": 2}))?;
        assert_eq!((change.successes, change.failures), (None, Some(2)));
        assert_eq!(serde_json::to_value(change)?, json!({"failures": 2}));
        let no_class = SheetHitPoints {
            current: 0,
            max: None,
            temporary: 0,
        };
        assert_eq!(
            serde_json::to_value(no_class)?,
            json!({"current": 0, "temporary": 0})
        );
        Ok(())
    }
}
