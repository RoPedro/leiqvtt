//! A sheet's race and what it makes the character proficient in (docs/CLASS_SHEETS.md
//! §6.9). "Race" is the 2014 word; the 2024 books' species are the same thing here.
//!
//! - `GET /campaigns/{id}/compendium/races` (`all_editions=true`: the caller's own "show
//!   all editions" choice) → [`CompendiumRaceList`]: the races this game shows, each with
//!   its subraces.
//! - `PUT /campaigns/{id}/documents/{document_id}/sheet/race` with
//!   [`SetSheetRaceRequest`] → [`crate::SheetFeatures`]. Ticks the skills the race gives
//!   and takes back the old race's.
//!
//! Errors: those of the sheet, `compendium_entry_not_found` (404, no such race or hidden
//! from this user), `sheet_race_invalid` (422, a subrace of another race, or a pick the
//! race doesn't offer).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::CompendiumEntrySummary;

/// A race with its subraces, as a sheet offers them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompendiumRace {
    /// The `race` entry's compendium key.
    pub key: String,
    pub name: String,
    /// Source code, for example `PHB`.
    pub source: String,
    /// By name, which leaves the race out ("High", not "Elf (High)"). Empty when the race
    /// has none.
    pub subraces: Vec<CompendiumEntrySummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CompendiumRaceList {
    pub races: Vec<CompendiumRace>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetGrantKind {
    Skill,
    Armor,
    Weapon,
    Tool,
    Language,
    /// A feat, from a background.
    Feat,
}

/// Something a character can be proficient in, or a feat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetGrant {
    pub kind: SheetGrantKind,
    /// A code to translate: a [`crate::SheetSkill`]; `light`, `medium`, `heavy` or
    /// `shield`; `simple` or `martial`; a language's English name in lowercase (`deep
    /// speech`), or `other` for one only the race's text names. Single weapons, tools and
    /// anything unknown are the compendium's own words, to show as they are.
    pub value: String,
    /// A feat's name; its `value` is its compendium key. Not needed in requests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
}

/// A proficiency on the sheet and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetGrantLine {
    #[serde(flatten)]
    pub grant: SheetGrant,
    /// The race's, background's or class's name.
    pub origin: String,
}

/// "Choose `count` of these", from the race or background.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetGrantChoice {
    pub count: u32,
    pub options: Vec<SheetGrant>,
    /// At most `count`; fewer while the player hasn't decided.
    pub picked: Vec<SheetGrant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SetSheetRaceRequest {
    /// The race's compendium key; missing to remove the race.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub race_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subrace_key: Option<String>,
    /// Everything picked from the race's choices. Missing: keep the picks that still fit
    /// while the race stays the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub picks: Option<Vec<SheetGrant>>,
    /// The viewer's own "show all editions" choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub all_editions: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sheet_race_json_round_trip() -> Result<(), serde_json::Error> {
        let request: SetSheetRaceRequest = serde_json::from_value(json!({
            "race_key": "elf|phb",
            "picks": [{"kind": "skill", "value": "sleight_of_hand"}]
        }))?;
        assert_eq!(request.subrace_key, None);
        assert_eq!(
            request.picks.as_deref().map(|p| p[0].kind),
            Some(SheetGrantKind::Skill)
        );

        let line = SheetGrantLine {
            grant: SheetGrant {
                kind: SheetGrantKind::Weapon,
                value: "longsword".into(),
                name: None,
            },
            origin: "Elf".into(),
        };
        let value = serde_json::to_value(&line)?;
        assert_eq!(
            value,
            json!({"kind": "weapon", "value": "longsword", "origin": "Elf"})
        );
        assert_eq!(serde_json::from_value::<SheetGrantLine>(value)?, line);
        Ok(())
    }
}
