//! Attacks and spells on a sheet (docs/TODO.md §6, "Attacks and spells"): the classic
//! sheet's "Attacks & Spellcasting" box, split into an Attacks tab and a Spells tab.
//!
//! The definition is what the player sets up (or what the compendium filled in); the
//! numbers next to it (attack bonus, save DC, damage formulas) are computed by the
//! server's rules crate, like every other sheet number.
//!
//! Under `/campaigns/{id}/documents/{document_id}/sheet`:
//! - `POST actions` with [`SheetActionDefinition`] → [`crate::Sheet`] (the new action
//!   is the last of `actions`).
//! - `PUT actions/{action_id}` with [`SheetActionDefinition`] → [`crate::Sheet`].
//! - `DELETE actions/{action_id}` → [`crate::Sheet`].
//! - `POST actions/{action_id}/rolls` with [`SheetActionRollRequest`] →
//!   [`SheetActionCard`]: the server rolls the attack and, if the sheet says so or there
//!   is no attack, the damage, and posts the card to the chat.
//! - `POST actions/draft` with [`SheetActionDraftRequest`] → [`SheetActionDefinition`]:
//!   a compendium weapon or spell turned into an action, not stored; the editor shows it
//!   for the player to adjust and save.
//!
//! Errors: `sheet_action_not_found` (404), `sheet_action_invalid` (422, the message says
//! which limit), `sheet_slot_level_invalid` (422), `sheet_roll_not_found` (404,
//! `damage_for` isn't an attack card of this action), `compendium_entry_not_found`
//! (404), `compendium_entry_not_actionable` (422, not a weapon or spell), plus the sheet
//! errors.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{RollVisibility, SheetAbility};

/// Damage parts per action.
pub const SHEET_DAMAGE_PARTS_MAX: usize = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetActionKind {
    #[default]
    Attack,
    Spell,
}

/// The ability modifier added to an attack or damage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetActionAbility {
    #[default]
    None,
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
    /// The better of Strength and Dexterity.
    Finesse,
    /// The sheet's spellcasting ability.
    Spellcasting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SheetDamageType {
    Acid,
    Bludgeoning,
    Cold,
    Fire,
    Force,
    Lightning,
    Necrotic,
    Piercing,
    Poison,
    Psychic,
    Radiant,
    Slashing,
    Thunder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetAttack {
    pub ability: SheetActionAbility,
    pub proficient: bool,
    /// Flat bonus (magic), -100 to 100.
    pub bonus: i32,
    /// A natural roll of this or higher is a critical hit: 2 to 20.
    pub crit_threshold: i32,
}

/// Dice from a character level on (cantrips).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetLevelDice {
    pub level: i32,
    pub dice: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetDamage {
    /// A dice expression (`1d8`, `2d6 + 1d4`), or empty for flat damage.
    pub dice: String,
    pub ability: SheetActionAbility,
    pub bonus: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub damage_type: Option<SheetDamageType>,
    /// Extra dice on a critical hit, on top of the doubled dice.
    #[serde(default)]
    pub crit_dice: String,
    /// Cantrip dice by character level, lowest level first.
    #[serde(default)]
    pub level_dice: Vec<SheetLevelDice>,
    /// Dice added per spell slot level above the spell's level.
    #[serde(default)]
    pub upcast_dice: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
#[ts(export)]
pub enum SheetSaveDc {
    /// 8 + proficiency bonus + spellcasting modifier.
    Spellcasting,
    /// 1 to 100.
    Fixed(i32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetActionSave {
    pub ability: SheetAbility,
    pub dc: SheetSaveDc,
    /// A success takes half the damage.
    #[serde(default)]
    pub half_on_success: bool,
    /// Anything else the save does, as written by the player.
    #[serde(default)]
    pub effect: String,
}

/// The compendium entry an action was filled from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetActionSource {
    /// `item` or `spell`.
    pub kind: String,
    pub key: String,
}

/// An action as the player sets it up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetActionDefinition {
    pub kind: SheetActionKind,
    /// 1 to 100 characters.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attack: Option<SheetAttack>,
    /// Up to [`SHEET_DAMAGE_PARTS_MAX`].
    #[serde(default)]
    pub damage: Vec<SheetDamage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub save: Option<SheetActionSave>,
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub description: String,
    /// Spells: 0 (cantrip) to 9.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub spell_level: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<SheetActionSource>,
}

/// An action with the numbers the sheet shows next to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetAction {
    pub id: String,
    pub definition: SheetActionDefinition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attack_bonus: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub save_dc: Option<i32>,
    /// One per damage part, at the spell's own level and not critical (`1d8 + 3`);
    /// `null` when a part's dice don't parse.
    pub damage_formulas: Vec<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetActionDraftRequest {
    /// `item` (weapons) or `spell`.
    pub kind: String,
    pub key: String,
    /// Read the entry even if it belongs to the edition the game hides (the viewer's
    /// "show all editions").
    #[serde(default)]
    #[ts(optional)]
    pub all_editions: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetActionRollRequest {
    /// The spell slot for a leveled spell (its level to 9); its own level if missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slot_level: Option<i32>,
    /// Rolls only the damage of an earlier attack card (its chat entry id): critical
    /// and slot level come from that card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub damage_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub visibility: Option<RollVisibility>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetAttackRoll {
    /// The d20 as rolled.
    pub natural: u32,
    pub bonus: i32,
    #[ts(type = "number")]
    pub total: i64,
    pub critical: bool,
    /// A natural 1.
    pub fumble: bool,
}

/// One die term's results (`2d6` → two values).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetDiceResult {
    pub sides: u32,
    pub values: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetDamageRoll {
    /// The formula rolled, crit and slot included (`2d8 + 1d8 + 4`).
    pub formula: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub damage_type: Option<SheetDamageType>,
    pub dice: Vec<SheetDiceResult>,
    #[ts(type = "number")]
    pub total: i64,
}

/// What targets roll against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetSaveCall {
    pub ability: SheetAbility,
    pub dc: i32,
    pub half_on_success: bool,
    #[serde(default)]
    pub effect: String,
}

/// An attack or spell rolled from a sheet, as posted to the chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SheetActionCard {
    pub document_id: String,
    pub sheet_name: String,
    pub action_id: String,
    pub action_name: String,
    pub action_kind: SheetActionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slot_level: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attack: Option<SheetAttackRoll>,
    #[serde(default)]
    pub damage: Vec<SheetDamageRoll>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub save: Option<SheetSaveCall>,
    /// The damage wasn't rolled yet: clients offer a "Roll damage" button that sends
    /// `damage_for` with this card's chat entry id.
    #[serde(default)]
    pub damage_pending: bool,
    /// The damage was rolled as a critical hit.
    #[serde(default)]
    pub critical: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn action_json_round_trip() -> Result<(), serde_json::Error> {
        let definition: SheetActionDefinition = serde_json::from_value(json!({
            "kind": "spell", "name": "Fireball", "spell_level": 3,
            "damage": [{"dice": "8d6", "ability": "none", "bonus": 0, "damage_type": "fire",
                        "upcast_dice": "1d6"}],
            "save": {"ability": "dex", "dc": {"type": "spellcasting"}, "half_on_success": true}
        }))?;
        assert_eq!(definition.kind, SheetActionKind::Spell);
        assert_eq!(
            definition.damage[0].damage_type,
            Some(SheetDamageType::Fire)
        );
        assert_eq!(definition.damage[0].crit_dice, "");
        assert_eq!(
            definition.save.as_ref().map(|s| s.dc),
            Some(SheetSaveDc::Spellcasting)
        );
        let value = serde_json::to_value(&definition)?;
        assert_eq!(
            serde_json::from_value::<SheetActionDefinition>(value)?,
            definition
        );

        let roll: SheetActionRollRequest = serde_json::from_value(json!({"slot_level": 5}))?;
        assert_eq!((roll.slot_level, roll.damage_for), (Some(5), None));
        let card = SheetActionCard {
            document_id: "d".into(),
            sheet_name: "Ana".into(),
            action_id: "a".into(),
            action_name: "Longsword".into(),
            action_kind: SheetActionKind::Attack,
            slot_level: None,
            attack: Some(SheetAttackRoll {
                natural: 20,
                bonus: 5,
                total: 25,
                critical: true,
                fumble: false,
            }),
            damage: Vec::new(),
            save: None,
            damage_pending: true,
            critical: false,
        };
        let value = serde_json::to_value(&card)?;
        assert_eq!(value["attack"]["critical"], true);
        assert_eq!(serde_json::from_value::<SheetActionCard>(value)?, card);
        Ok(())
    }
}
