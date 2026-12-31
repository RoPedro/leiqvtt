//! Character sheets, the classic sheet's first part (docs/TODO.md §6): level, ability
//! scores, saving throws and skills. The server computes every number with the rules
//! crate, so all sheet front ends show the same values (docs/TODO.md §6, "Two sheet
//! front ends, one backend").
//!
//! A sheet belongs to a document (`documents/{id}`); whoever may see the document may
//! see its sheet. Its owner and the GM may edit it.
//!
//! - `GET /campaigns/{id}/documents/{document_id}/sheet` → [`Sheet`]
//! - `PATCH …/sheet` with [`UpdateSheetRequest`] → [`Sheet`]. Only the fields sent change,
//!   so two people editing different parts don't undo each other.
//! - `POST …/sheet/rolls` with [`SheetRollRequest`] → [`crate::RollResult`]: the server
//!   adds the sheet's own bonus (a client can't pick it) and posts the roll to the chat.
//!
//! Changes reach other viewers as [`crate::ServerFrame::SheetChanged`].
//!
//! Errors: `document_not_found` (404), `sheet_not_found` (404, the document has no
//! sheet), `forbidden` (403), `sheet_value_invalid` (422), `sheet_hit_points_invalid` (422).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ActorKind, RollVisibility};

/// Lowest and highest ability score.
pub const ABILITY_SCORE_MIN: i32 = 0;
pub const ABILITY_SCORE_MAX: i32 = 30;
/// Highest character level (past 20 is homebrew).
pub const CHARACTER_LEVEL_MAX: i32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetAbility {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetSkill {
    Acrobatics,
    AnimalHandling,
    Arcana,
    Athletics,
    Deception,
    History,
    Insight,
    Intimidation,
    Investigation,
    Medicine,
    Nature,
    Perception,
    Performance,
    Persuasion,
    Religion,
    SleightOfHand,
    Stealth,
    Survival,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetProficiency {
    #[default]
    None,
    /// Half the proficiency bonus, rounded down (Jack of All Trades).
    Half,
    Proficient,
    /// Twice the proficiency bonus.
    Expertise,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetAlignment {
    /// Not chosen.
    #[default]
    None,
    LawfulGood,
    NeutralGood,
    ChaoticGood,
    LawfulNeutral,
    Neutral,
    ChaoticNeutral,
    LawfulEvil,
    NeutralEvil,
    ChaoticEvil,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetAbilityValue {
    pub ability: SheetAbility,
    pub score: i32,
    pub modifier: i32,
    pub save_bonus: i32,
    pub save_proficiency: SheetProficiency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetSkillValue {
    pub skill: SheetSkill,
    pub ability: SheetAbility,
    pub bonus: i32,
    pub proficiency: SheetProficiency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sheet {
    pub document_id: String,
    /// Grows with every edit of the sheet. Answers and live updates can arrive out of
    /// order: keep the highest.
    #[serde(default)]
    #[ts(type = "number")]
    pub version: i64,
    pub actor_id: String,
    pub kind: ActorKind,
    /// The document's title.
    pub name: String,
    /// Whether this viewer may edit it (its owner, or the GM).
    pub can_edit: bool,
    pub level: i32,
    #[serde(default)]
    pub alignment: SheetAlignment,
    pub proficiency_bonus: i32,
    /// All six, in order: str, dex, con, int, wis, cha.
    pub abilities: Vec<SheetAbilityValue>,
    /// All 18, in alphabetical order of their codes.
    pub skills: Vec<SheetSkillValue>,
    pub passive_perception: i32,
    #[serde(default)]
    pub passive_insight: i32,
    pub initiative: i32,
    /// Missing when this viewer may not know them: an NPC's, for players.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hit_points: Option<crate::SheetHitPoints>,
    /// Missing when the hit points are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub death_saves: Option<crate::SheetDeathSaves>,
    /// The ability spells use; `null` until the player picks one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub spellcasting_ability: Option<SheetAbility>,
    /// 8 + proficiency bonus + spellcasting modifier.
    #[serde(default)]
    pub spell_save_dc: i32,
    /// Proficiency bonus + spellcasting modifier.
    #[serde(default)]
    pub spell_attack_bonus: i32,
    /// Attacks and spells, in the order they were added (protocol `sheet_action`).
    #[serde(default)]
    pub actions: Vec<crate::SheetAction>,
    /// Damage is rolled right after an attack instead of from a chat button.
    #[serde(default)]
    pub auto_damage: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AbilityScoreChange {
    pub ability: SheetAbility,
    /// [`ABILITY_SCORE_MIN`] to [`ABILITY_SCORE_MAX`].
    pub score: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SaveProficiencyChange {
    pub ability: SheetAbility,
    pub proficiency: SheetProficiency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillProficiencyChange {
    pub skill: SheetSkill,
    pub proficiency: SheetProficiency,
}

/// Only what is sent changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UpdateSheetRequest {
    /// 1 to [`CHARACTER_LEVEL_MAX`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub level: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub alignment: Option<SheetAlignment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AbilityScoreChange>>", optional)]
    pub abilities: Vec<AbilityScoreChange>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SaveProficiencyChange>>", optional)]
    pub save_proficiencies: Vec<SaveProficiencyChange>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SkillProficiencyChange>>", optional)]
    pub skill_proficiencies: Vec<SkillProficiencyChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub spellcasting_ability: Option<SheetAbility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub auto_damage: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hit_points: Option<crate::SheetHitPointsChange>,
    /// A new amount or a decrease; temporary hit points never add up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub temporary_hit_points: Option<crate::SheetHitPointsEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub death_saves: Option<crate::SheetDeathSavesChange>,
}

/// What a sheet roll is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum SheetCheck {
    /// An ability check: d20 + the modifier.
    Ability(SheetAbility),
    /// A saving throw.
    Save(SheetAbility),
    Skill(SheetSkill),
    /// An unmodified d20. The sheet counts the result: under 10 a failure, a 1 two; 10 or
    /// more a success, a 20 all three.
    DeathSave,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetRollRequest {
    pub check: SheetCheck,
    #[serde(default)]
    #[ts(optional)]
    pub visibility: Option<RollVisibility>,
}

/// What a roll was for, shown in the chat ("Thorin: Athletics").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RollLabel {
    pub document_id: String,
    /// The sheet's name when it was rolled.
    pub sheet_name: String,
    pub check: SheetCheck,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sheet_json_round_trip() -> Result<(), serde_json::Error> {
        let request: UpdateSheetRequest = serde_json::from_value(json!({
            "abilities": [{"ability": "str", "score": 16}],
            "skill_proficiencies": [{"skill": "sleight_of_hand", "proficiency": "expertise"}]
        }))?;
        assert_eq!(request.level, None);
        assert_eq!(request.abilities[0].ability, SheetAbility::Str);
        assert_eq!(
            request.skill_proficiencies[0].skill,
            SheetSkill::SleightOfHand
        );
        assert!(request.save_proficiencies.is_empty());
        assert_eq!(
            serde_json::to_value(UpdateSheetRequest::default())?,
            json!({})
        );

        let roll: SheetRollRequest =
            serde_json::from_value(json!({"check": {"type": "save", "data": "wis"}}))?;
        assert_eq!(roll.check, SheetCheck::Save(SheetAbility::Wis));
        let roll: SheetRollRequest =
            serde_json::from_value(json!({"check": {"type": "death_save"}}))?;
        assert_eq!(roll.check, SheetCheck::DeathSave);

        let sheet = Sheet {
            document_id: "d".into(),
            version: 7,
            actor_id: "a".into(),
            kind: ActorKind::Pc,
            name: "Thorin".into(),
            can_edit: true,
            level: 5,
            alignment: SheetAlignment::ChaoticGood,
            proficiency_bonus: 3,
            abilities: vec![SheetAbilityValue {
                ability: SheetAbility::Str,
                score: 16,
                modifier: 3,
                save_bonus: 6,
                save_proficiency: SheetProficiency::Proficient,
            }],
            skills: vec![SheetSkillValue {
                skill: SheetSkill::AnimalHandling,
                ability: SheetAbility::Wis,
                bonus: -1,
                proficiency: SheetProficiency::None,
            }],
            passive_perception: 9,
            passive_insight: 9,
            initiative: 2,
            hit_points: Some(crate::SheetHitPoints {
                current: -3,
                max: Some(44),
                temporary: 5,
            }),
            death_saves: Some(crate::SheetDeathSaves {
                successes: 1,
                failures: 2,
            }),
            spellcasting_ability: Some(SheetAbility::Int),
            spell_save_dc: 12,
            spell_attack_bonus: 4,
            actions: Vec::new(),
            auto_damage: false,
        };
        let value = serde_json::to_value(&sheet)?;
        assert_eq!(value["skills"][0]["skill"], "animal_handling");
        assert_eq!(value["alignment"], "chaotic_good");
        assert_eq!(value["abilities"][0]["save_proficiency"], "proficient");
        assert_eq!(serde_json::from_value::<Sheet>(value)?, sheet);
        Ok(())
    }
}
