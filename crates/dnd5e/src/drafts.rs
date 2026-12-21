//! Attacks and spells filled in from 5etools compendium entries: a longsword or Fire
//! Bolt picked in the sheet's editor arrives with every field set, still editable
//! (docs/TODO.md §6, "Attacks and spells").
//!
//! Only structured data and tags are read (`dmg1`, `dmgType`, `property`, `range`,
//! `bonusWeapon`, `critThreshold` for weapons; `level`, `spellAttack`, `savingThrow`,
//! `{@damage}` tags, `scalingLevelDice`, `{@scaledamage}` for spells). The description
//! is the entry's own text with its tags turned into plain words.

use std::collections::BTreeMap;

use leiqvtt_compendium::strip_tags;
use serde_json::Value;

use crate::actions::{
    AbilityChoice, Action, ActionKind, ActionSave, AttackRoll, CompendiumRef, DAMAGE_PARTS_MAX,
    DamagePart, SaveDc, level_dice_from,
};
use crate::core::{Ability, DamageType};
use crate::rollable::{Rollable, extract};

/// Why an entry can't become an action.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DraftError {
    #[error("only weapons and spells can be added as attacks or spells")]
    NotActionable,
}

/// A weapon (compendium kind `item`) as an attack.
pub fn weapon(key: &str, data: &Value) -> Result<Action, DraftError> {
    let code = |field: &str| {
        data.get(field)
            .and_then(Value::as_str)
            .map(|s| s.split('|').next().unwrap_or(s).to_owned())
    };
    let item_type = code("type").unwrap_or_default();
    let damage_dice = data.get("dmg1").and_then(Value::as_str);
    let is_weapon = data.get("weapon").and_then(Value::as_bool) == Some(true)
        || damage_dice.is_some()
        || matches!(item_type.as_str(), "M" | "R");
    if !is_weapon {
        return Err(DraftError::NotActionable);
    }
    let properties: Vec<String> = data
        .get("property")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|p| p.as_str().or_else(|| p.get("uid").and_then(Value::as_str)))
                .map(|p| p.split('|').next().unwrap_or(p).to_owned())
                .collect()
        })
        .unwrap_or_default();
    let ability = if properties.iter().any(|p| p == "F") {
        AbilityChoice::Finesse
    } else if item_type == "R" {
        AbilityChoice::Dex
    } else {
        AbilityChoice::Str
    };
    let signed = |field: &str| {
        data.get(field)
            .and_then(Value::as_str)
            .and_then(|s| s.trim().trim_start_matches('+').parse::<i32>().ok())
            .unwrap_or(0)
    };
    let magic = signed("bonusWeapon");
    let attack = AttackRoll {
        ability,
        proficient: true,
        bonus: magic + signed("bonusWeaponAttack"),
        crit_threshold: data
            .get("critThreshold")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| (2..=20).contains(n))
            .unwrap_or(20),
    };
    let damage = damage_dice
        .map(|dice| DamagePart {
            dice: dice.to_owned(),
            ability,
            bonus: magic + signed("bonusWeaponDamage"),
            damage_type: code("dmgType").as_deref().and_then(damage_code),
            ..DamagePart::default()
        })
        .into_iter()
        .collect();
    let range = data
        .get("range")
        .and_then(Value::as_str)
        .map(|r| format!("{r} ft."))
        .unwrap_or_default();
    Ok(Action {
        kind: ActionKind::Attack,
        name: name(data),
        attack: Some(attack),
        damage,
        range,
        description: description(data),
        compendium: Some(CompendiumRef {
            kind: "item".into(),
            key: key.to_owned(),
        }),
        ..Action::default()
    })
}

/// A spell (compendium kind `spell`).
pub fn spell(key: &str, data: &Value) -> Action {
    let level = data
        .get("level")
        .and_then(Value::as_i64)
        .and_then(|l| i32::try_from(l).ok())
        .filter(|l| (0..=9).contains(l));
    let attack = data
        .get("spellAttack")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .map(|_| AttackRoll {
            ability: AbilityChoice::Spellcasting,
            proficient: true,
            bonus: 0,
            crit_threshold: 20,
        });
    let entries_text = text_of(data.get("entries"));
    let save = data
        .get("savingThrow")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .and_then(Ability::parse)
        .map(|ability| ActionSave {
            ability,
            dc: SaveDc::Spellcasting,
            half_on_success: entries_text.contains("half as much damage"),
            effect: String::new(),
        });

    // One part per damage type, in the order the text deals them.
    let rolled: Vec<(String, Option<DamageType>)> =
        extract(data.get("entries").unwrap_or(&Value::Null))
            .into_iter()
            .filter_map(|r| match r {
                Rollable::Damage {
                    formula,
                    damage_type,
                    ..
                } if parses(&formula) => Some((formula, damage_type)),
                _ => None,
            })
            .collect();
    let mut damage: Vec<DamagePart> = Vec::new();
    for (formula, kind) in &rolled {
        if let Some(kind) = kind
            && damage.len() < DAMAGE_PARTS_MAX
            && !damage.iter().any(|p| p.damage_type == Some(*kind))
        {
            damage.push(DamagePart {
                dice: formula.clone(),
                damage_type: Some(*kind),
                ..DamagePart::default()
            });
        }
    }
    // No typed damage in the text ("3d8 damage of the type you choose"): the first dice,
    // typed when the spell lists exactly one damage type.
    if damage.is_empty()
        && let Some((formula, _)) = rolled.first()
    {
        let inflicts: Vec<DamageType> = data
            .get("damageInflict")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .filter_map(DamageType::parse)
                    .collect()
            })
            .unwrap_or_default();
        damage.push(DamagePart {
            dice: formula.clone(),
            damage_type: if inflicts.len() == 1 {
                inflicts.first().copied()
            } else {
                None
            },
            ..DamagePart::default()
        });
    }
    apply_cantrip_scaling(data.get("scalingLevelDice"), &mut damage);
    apply_upcast(data.get("entriesHigherLevel"), &mut damage);

    Action {
        kind: ActionKind::Spell,
        name: name(data),
        attack,
        damage,
        save,
        range: spell_range(data.get("range")),
        description: description(data),
        spell_level: level,
        compendium: Some(CompendiumRef {
            kind: "spell".into(),
            key: key.to_owned(),
        }),
        ..Action::default()
    }
}

/// `scalingLevelDice` (one object or a list): `{"scaling": {"1": "1d10", "5": "2d10"}}`.
/// Each goes to the part whose dice match its level-1 dice, else to the first part.
fn apply_cantrip_scaling(scaling: Option<&Value>, damage: &mut [DamagePart]) {
    let list: Vec<&Value> = match scaling {
        Some(Value::Array(items)) => items.iter().collect(),
        Some(v @ Value::Object(_)) => vec![v],
        _ => return,
    };
    for (i, item) in list.into_iter().enumerate() {
        let Some(map) = item.get("scaling").and_then(Value::as_object) else {
            continue;
        };
        let levels: BTreeMap<i32, String> = map
            .iter()
            .filter_map(|(level, dice)| Some((level.parse().ok()?, dice.as_str()?.to_owned())))
            // Some scale a modifier, not dice (`{{spellcasting_mod}}`): those stay as typed.
            .filter(|(_, dice)| parses(dice))
            .collect();
        let Some(first) = levels.values().next().cloned() else {
            continue;
        };
        let target = damage
            .iter()
            .position(|p| p.dice == first && p.level_dice.is_empty())
            .or(if i < damage.len() { Some(i) } else { None });
        if let Some(part) = target.and_then(|t| damage.get_mut(t)) {
            part.dice = first;
            part.level_dice = level_dice_from(&levels);
        }
    }
}

/// `{@scaledamage 8d6|3-9|1d6}` in the "At Higher Levels" text: 1d6 per slot level above.
fn apply_upcast(higher: Option<&Value>, damage: &mut [DamagePart]) {
    let mut strings = Vec::new();
    collect(higher.unwrap_or(&Value::Null), &mut strings);
    for text in strings {
        for token in leiqvtt_compendium::tokenize(text) {
            let leiqvtt_compendium::Token::Tag { name, args } = token else {
                continue;
            };
            if name != "scaledamage" {
                continue;
            }
            let (Some(base), Some(per)) = (args.first(), args.get(2)) else {
                continue;
            };
            let (base, per) = (base.trim(), per.trim());
            if !parses(per) {
                continue;
            }
            let target = damage
                .iter()
                .position(|p| p.dice.replace(' ', "") == base.replace(' ', ""))
                .or(if damage.is_empty() { None } else { Some(0) });
            if let Some(part) = target.and_then(|t| damage.get_mut(t))
                && part.upcast_dice.is_empty()
            {
                part.upcast_dice = per.to_owned();
            }
        }
    }
}

fn parses(dice: &str) -> bool {
    leiqvtt_model::dice::parse(dice).is_ok()
}

fn spell_range(range: Option<&Value>) -> String {
    let Some(range) = range else {
        return String::new();
    };
    let distance = range.get("distance");
    let unit = distance
        .and_then(|d| d.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let amount = distance
        .and_then(|d| d.get("amount"))
        .and_then(Value::as_i64);
    match (unit, amount) {
        ("feet", Some(n)) => format!("{n} ft."),
        ("miles", Some(n)) => format!("{n} mi."),
        ("touch", _) => "Touch".into(),
        ("self", _) => "Self".into(),
        ("sight", _) => "Sight".into(),
        ("unlimited", _) => "Unlimited".into(),
        _ => String::new(),
    }
}

/// 5etools damage type codes on items.
fn damage_code(code: &str) -> Option<DamageType> {
    Some(match code {
        "A" => DamageType::Acid,
        "B" => DamageType::Bludgeoning,
        "C" => DamageType::Cold,
        "F" => DamageType::Fire,
        "O" => DamageType::Force,
        "L" => DamageType::Lightning,
        "N" => DamageType::Necrotic,
        "P" => DamageType::Piercing,
        "I" => DamageType::Poison,
        "Y" => DamageType::Psychic,
        "R" => DamageType::Radiant,
        "S" => DamageType::Slashing,
        "T" => DamageType::Thunder,
        _ => return None,
    })
}

fn name(data: &Value) -> String {
    data.get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .take(crate::actions::ACTION_NAME_MAX)
        .collect()
}

fn collect<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
        Value::Object(map) => {
            for (key, v) in map {
                if key != "type" {
                    collect(v, out);
                }
            }
        }
        _ => {}
    }
}

/// The text of `entries`, tags turned into plain words, one paragraph per string.
fn text_of(entries: Option<&Value>) -> String {
    let mut strings = Vec::new();
    collect(entries.unwrap_or(&Value::Null), &mut strings);
    strings
        .into_iter()
        .map(strip_tags)
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The entry's text and its "At Higher Levels" part, within the description limit.
fn description(data: &Value) -> String {
    let mut text = text_of(data.get("entries"));
    let higher = text_of(data.get("entriesHigherLevel"));
    if !higher.is_empty() {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&higher);
    }
    text.chars()
        .take(crate::actions::ACTION_DESCRIPTION_MAX)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::validate;
    use serde_json::json;

    #[test]
    fn weapons_become_attacks() {
        let longsword = weapon(
            "+1 longsword|dmg",
            &json!({"name": "+1 Longsword", "type": "M", "dmg1": "1d8", "dmg2": "1d10",
                    "dmgType": "S", "property": ["V"], "bonusWeapon": "+1", "weapon": true}),
        )
        .unwrap();
        let attack = longsword.attack.as_ref().unwrap();
        assert_eq!(
            (
                attack.ability,
                attack.proficient,
                attack.bonus,
                attack.crit_threshold
            ),
            (AbilityChoice::Str, true, 1, 20)
        );
        assert_eq!(longsword.damage[0].dice, "1d8");
        assert_eq!(longsword.damage[0].bonus, 1);
        assert_eq!(longsword.damage[0].damage_type, Some(DamageType::Slashing));
        assert_eq!(longsword.range, "");
        assert_eq!(validate(&longsword), Ok(()));

        let dagger = weapon(
            "dagger|phb",
            &json!({"name": "Dagger", "type": "M", "dmg1": "1d4", "dmgType": "P",
                    "property": ["F", "L", "T"], "range": "20/60"}),
        )
        .unwrap();
        assert_eq!(dagger.attack.unwrap().ability, AbilityChoice::Finesse);
        assert_eq!(dagger.damage[0].ability, AbilityChoice::Finesse);
        assert_eq!(dagger.range, "20/60 ft.");

        let longbow = weapon(
            "longbow|xphb",
            &json!({"name": "Longbow", "type": "R|XPHB", "dmg1": "1d8", "dmgType": "P",
                    "property": ["A|XPHB", "2H|XPHB"], "range": "150/600", "critThreshold": 19}),
        )
        .unwrap();
        let attack = longbow.attack.unwrap();
        assert_eq!(
            (attack.ability, attack.crit_threshold),
            (AbilityChoice::Dex, 19)
        );

        assert_eq!(
            weapon("rope|phb", &json!({"name": "Rope", "type": "G"})),
            Err(DraftError::NotActionable)
        );
    }

    #[test]
    fn spells_become_spells() {
        let fire_bolt = spell(
            "fire bolt|phb",
            &json!({"name": "Fire Bolt", "level": 0, "spellAttack": ["R"],
                "damageInflict": ["fire"],
                "range": {"type": "point", "distance": {"type": "feet", "amount": 120}},
                "scalingLevelDice": {"label": "fire damage",
                    "scaling": {"1": "1d10", "5": "2d10", "11": "3d10", "17": "4d10"}},
                "entries": ["You hurl a mote of fire. On a hit, the target takes {@damage 1d10} fire damage.",
                    "This spell's damage increases by {@damage 1d10} when you reach 5th level ({@damage 2d10})."]}),
        );
        assert_eq!(fire_bolt.kind, ActionKind::Spell);
        assert_eq!(fire_bolt.spell_level, Some(0));
        assert_eq!(fire_bolt.range, "120 ft.");
        assert_eq!(
            fire_bolt.attack.as_ref().map(|a| a.ability),
            Some(AbilityChoice::Spellcasting)
        );
        assert_eq!(fire_bolt.damage.len(), 1);
        assert_eq!(fire_bolt.damage[0].level_dice.len(), 4);
        assert!(fire_bolt.description.contains("1d10 fire damage"));
        assert_eq!(validate(&fire_bolt), Ok(()));

        let meteor = spell(
            "meteor swarm|phb",
            &json!({"name": "Meteor Swarm", "level": 9, "savingThrow": ["dexterity"],
                "entries": ["Each creature takes {@damage 20d6} fire damage and {@damage 20d6} bludgeoning damage on a failed save, or half as much damage on a successful one."]}),
        );
        let save = meteor.save.as_ref().unwrap();
        assert_eq!(
            (save.ability, save.dc, save.half_on_success),
            (Ability::Dex, SaveDc::Spellcasting, true)
        );
        assert!(meteor.attack.is_none());
        let types: Vec<_> = meteor.damage.iter().map(|p| p.damage_type).collect();
        assert_eq!(
            types,
            [Some(DamageType::Fire), Some(DamageType::Bludgeoning)]
        );

        let fireball = spell(
            "fireball|phb",
            &json!({"name": "Fireball", "level": 3, "savingThrow": ["dexterity"],
                "entries": ["Each creature takes {@damage 8d6} fire damage on a failed save, or half as much damage on a successful one."],
                "entriesHigherLevel": [{"type": "entries", "name": "At Higher Levels",
                    "entries": ["The damage increases by {@scaledamage 8d6|3-9|1d6} for each slot level above 3rd."]}]}),
        );
        assert_eq!(fireball.damage[0].upcast_dice, "1d6");

        let orb = spell(
            "chromatic orb|phb",
            &json!({"name": "Chromatic Orb", "level": 1, "spellAttack": ["R"],
                "damageInflict": ["acid", "cold", "fire"],
                "entries": ["The target takes {@damage 3d8} damage of the type you chose."]}),
        );
        assert_eq!(
            (orb.damage[0].dice.as_str(), orb.damage[0].damage_type),
            ("3d8", None)
        );
        let weapon_spell = spell(
            "spiritual weapon|phb",
            &json!({"name": "Spiritual Weapon", "level": 2, "spellAttack": ["M"],
                "damageInflict": ["force"],
                "entries": ["The target takes {@damage 1d8} + your spellcasting modifier."]}),
        );
        assert_eq!(weapon_spell.damage[0].damage_type, Some(DamageType::Force));
        assert!(
            fireball
                .description
                .contains("for each slot level above 3rd")
        );
    }
}
