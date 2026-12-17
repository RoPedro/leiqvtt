//! Roll buttons and limited uses, extracted from 5etools text tags.
//!
//! Only tags are read, never free prose: `{@hit 12}`, `{@damage 4d12 + 5}` (plus the
//! damage type written right after it), `{@dc 20}`, `{@actSave con}`, `{@atk mw}` /
//! `{@atkr m,r}`, `{@dice 1d10}`, `{@recharge 5}`. The text itself stays for display.

use std::sync::LazyLock;

use leiqvtt_compendium::{Token, tokenize};
use leiqvtt_model::dice;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Ability, DamageType};

/// Something the UI turns into a button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Rollable {
    /// An attack roll: d20 + `bonus`.
    Attack {
        bonus: i32,
        /// What kind of attack, when stated.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        kinds: Vec<AttackKind>,
    },
    /// Damage dice. `average` is the number printed before the dice, when there is one.
    Damage {
        formula: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        average: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        damage_type: Option<DamageType>,
    },
    /// A saving throw the targets make.
    Save {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<Ability>,
        dc: i32,
    },
    /// Other dice ("reforms in 1d10 days").
    Dice { formula: String },
    /// A d20 check with a bonus that isn't an attack (`{@d20 +5}`).
    Check { bonus: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackKind {
    Melee,
    Ranged,
    MeleeWeapon,
    RangedWeapon,
    MeleeSpell,
    RangedSpell,
}

/// Limited uses of a feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Uses {
    /// `max` uses per day (`max_lair` in its lair); `each` for "1/Day each".
    Daily {
        max: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_lair: Option<i32>,
        #[serde(default)]
        each: bool,
    },
    /// Recharges on a d6 of `min` or higher at the start of the creature's turn.
    Recharge { min: i32 },
    /// Recharges after a short or long rest (`long`: long rest only).
    Rest { long: bool },
}

/// Collects every rollable in 5etools entries, in reading order.
pub fn extract(entries: &Value) -> Vec<Rollable> {
    let mut out = Vec::new();
    let mut strings = Vec::new();
    collect_strings(entries, &mut strings);
    for text in strings {
        extract_text(text, &mut out);
    }
    out
}

fn collect_strings<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| collect_strings(v, out)),
        Value::Object(map) => {
            // Names first (a list item's name may hold a tag), then content.
            if let Some(Value::String(name)) = map.get("name") {
                out.push(name);
            }
            for (key, v) in map {
                if key != "name" && key != "type" {
                    collect_strings(v, out);
                }
            }
        }
        _ => {}
    }
}

static AVERAGE_BEFORE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)\s*\(\s*$").unwrap_or_else(|_| unreachable!()));
static TYPE_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*\)?\s*([A-Za-z]+)\s+damage").unwrap_or_else(|_| unreachable!())
});
static SAVE_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*([A-Za-z]+)\s+saving throw").unwrap_or_else(|_| unreachable!())
});

/// Extracts rollables from one string.
pub fn extract_text(text: &str, out: &mut Vec<Rollable>) {
    let tokens = tokenize(text);
    // A pending {@actSave con} waits for its {@dc}.
    let mut pending_save: Option<Ability> = None;
    for (i, token) in tokens.iter().enumerate() {
        let Token::Tag { name, args } = token else {
            continue;
        };
        let first = args.first().map(|s| s.trim()).unwrap_or("");
        let text_before = match i.checked_sub(1).map(|j| &tokens[j]) {
            Some(Token::Text(t)) => *t,
            _ => "",
        };
        let text_after = match tokens.get(i + 1) {
            Some(Token::Text(t)) => *t,
            _ => "",
        };
        match *name {
            "atk" | "atkr" => {
                let kinds = attack_kinds(name, first);
                // The {@hit} that follows fills in the bonus.
                out.push(Rollable::Attack { bonus: 0, kinds });
            }
            "hit" => {
                let Some(bonus) = parse_signed(first) else {
                    continue;
                };
                match out.last_mut() {
                    // An {@atk} tag waiting for its bonus.
                    Some(Rollable::Attack { bonus: b, .. }) if *b == 0 => *b = bonus,
                    _ => out.push(Rollable::Attack {
                        bonus,
                        kinds: Vec::new(),
                    }),
                }
            }
            "damage" => {
                let Some(formula) = normalize_formula(first) else {
                    continue;
                };
                let average = AVERAGE_BEFORE
                    .captures(text_before)
                    .and_then(|c| c[1].parse().ok());
                let damage_type = TYPE_AFTER
                    .captures(text_after)
                    .and_then(|c| DamageType::parse(&c[1]));
                out.push(Rollable::Damage {
                    formula,
                    average,
                    damage_type,
                });
            }
            "dice" | "autodice" => {
                if let Some(formula) = normalize_formula(first) {
                    out.push(Rollable::Dice { formula });
                }
            }
            "d20" => {
                if let Some(bonus) = parse_signed(first) {
                    out.push(Rollable::Check { bonus });
                }
            }
            "actSave" => pending_save = Ability::parse(first),
            "dc" => {
                let Some(dc) = first.parse().ok() else {
                    continue;
                };
                // 2024: "{@actSave con} {@dc 20}"; 2014: "{@dc 15} Dexterity saving throw".
                let ability = pending_save.take().or_else(|| {
                    SAVE_AFTER
                        .captures(text_after)
                        .and_then(|c| Ability::parse(&c[1]))
                });
                out.push(Rollable::Save { ability, dc });
            }
            _ => {}
        }
    }
}

fn attack_kinds(tag: &str, code: &str) -> Vec<AttackKind> {
    code.split(',')
        .filter_map(|c| match (tag, c.trim()) {
            ("atkr", "m") => Some(AttackKind::Melee),
            ("atkr", "r") => Some(AttackKind::Ranged),
            (_, "mw") => Some(AttackKind::MeleeWeapon),
            (_, "rw") => Some(AttackKind::RangedWeapon),
            (_, "ms") => Some(AttackKind::MeleeSpell),
            (_, "rs") => Some(AttackKind::RangedSpell),
            _ => None,
        })
        .collect()
}

fn parse_signed(text: &str) -> Option<i32> {
    text.trim().trim_start_matches('+').parse().ok()
}

/// A dice formula in normalized form, or `None` if it doesn't parse.
fn normalize_formula(text: &str) -> Option<String> {
    dice::parse(text).ok().map(|e| e.to_string())
}

static DAILY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\((\d+)/day( each)?(?:,? or (\d+)/day(?: each)? in lair)?\)")
        .unwrap_or_else(|_| unreachable!())
});
static COSTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\(costs (\d+) actions\)").unwrap_or_else(|_| unreachable!()));
static REST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)recharges after a (short or long|long) rest")
        .unwrap_or_else(|_| unreachable!())
});

/// Limited uses written in a feature's name: "(3/Day)", "(4/Day, or 5/Day in Lair)",
/// "{@recharge 5}", "(Recharges after a Short or Long Rest)".
pub fn uses_from_name(name: &str) -> Option<Uses> {
    for token in tokenize(name) {
        if let Token::Tag {
            name: "recharge",
            args,
        } = token
        {
            let min = args
                .first()
                .and_then(|a| a.trim().parse().ok())
                .unwrap_or(6);
            return Some(Uses::Recharge { min });
        }
    }
    if let Some(c) = DAILY.captures(name) {
        return Some(Uses::Daily {
            max: c[1].parse().ok()?,
            max_lair: c.get(3).and_then(|m| m.as_str().parse().ok()),
            each: c.get(2).is_some(),
        });
    }
    REST.captures(name).map(|c| Uses::Rest {
        long: c[1].eq_ignore_ascii_case("long"),
    })
}

/// "(Costs 2 Actions)" in a legendary action's name.
pub fn cost_from_name(name: &str) -> Option<i32> {
    COSTS.captures(name).and_then(|c| c[1].parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn attack_2024() {
        let rolls = extract(&json!([
            "{@atkr m,r} {@hit 12}, reach 5 ft. or range 120 ft. {@h}31 ({@damage 4d12 + 5}) Force damage."
        ]));
        assert_eq!(
            rolls,
            [
                Rollable::Attack {
                    bonus: 12,
                    kinds: vec![AttackKind::Melee, AttackKind::Ranged]
                },
                Rollable::Damage {
                    formula: "4d12 + 5".into(),
                    average: Some(31),
                    damage_type: Some(DamageType::Force)
                },
            ]
        );
    }

    #[test]
    fn attack_2014_with_two_damage_types() {
        let rolls = extract(&json!([
            "{@atk mw} {@hit 7} to hit, reach 10 ft., one target. {@h}15 ({@damage 2d10 + 4}) piercing damage plus 4 ({@damage 1d8}) fire damage."
        ]));
        assert_eq!(rolls.len(), 3);
        assert_eq!(
            rolls[0],
            Rollable::Attack {
                bonus: 7,
                kinds: vec![AttackKind::MeleeWeapon]
            }
        );
        assert!(matches!(
            &rolls[2],
            Rollable::Damage {
                average: Some(4),
                damage_type: Some(DamageType::Fire),
                ..
            }
        ));
    }

    #[test]
    fn saves_in_both_editions() {
        let rolls = extract(&json!([
            "{@actSave con} {@dc 20}, each creature in a 20-foot Emanation. {@actSaveFail} 31 ({@damage 9d6}) Necrotic damage.",
            "Each creature must make a {@dc 15} Dexterity saving throw, taking 22 ({@damage 5d8}) lightning damage."
        ]));
        assert_eq!(
            rolls[0],
            Rollable::Save {
                ability: Some(Ability::Con),
                dc: 20
            }
        );
        assert!(matches!(
            &rolls[1],
            Rollable::Damage {
                average: Some(31),
                damage_type: Some(DamageType::Necrotic),
                ..
            }
        ));
        assert_eq!(
            rolls[2],
            Rollable::Save {
                ability: Some(Ability::Dex),
                dc: 15
            }
        );
        assert!(matches!(
            &rolls[3],
            Rollable::Damage {
                damage_type: Some(DamageType::Lightning),
                ..
            }
        ));
    }

    #[test]
    fn other_dice_and_nested_entries() {
        let rolls = extract(&json!([{
            "type": "list",
            "items": [{"type": "item", "name": "Burst", "entries": ["reforms in {@dice 1d10} days"]}]
        }]));
        assert_eq!(
            rolls,
            [Rollable::Dice {
                formula: "1d10".into()
            }]
        );
    }

    #[test]
    fn uses_in_names() {
        assert_eq!(
            uses_from_name("Legendary Resistance (4/Day, or 5/Day in Lair)"),
            Some(Uses::Daily {
                max: 4,
                max_lair: Some(5),
                each: false
            })
        );
        assert_eq!(
            uses_from_name("Legendary Resistance (3/Day)"),
            Some(Uses::Daily {
                max: 3,
                max_lair: None,
                each: false
            })
        );
        assert_eq!(
            uses_from_name("Fire Breath {@recharge 5}"),
            Some(Uses::Recharge { min: 5 })
        );
        assert_eq!(
            uses_from_name("Gaze {@recharge}"),
            Some(Uses::Recharge { min: 6 })
        );
        assert_eq!(
            uses_from_name("Shapechange (Recharges after a Short or Long Rest)"),
            Some(Uses::Rest { long: false })
        );
        assert_eq!(uses_from_name("Multiattack"), None);
        assert_eq!(cost_from_name("Wing Attack (Costs 2 Actions)"), Some(2));
    }
}
