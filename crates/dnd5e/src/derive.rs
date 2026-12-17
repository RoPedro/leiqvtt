//! **Derived** values (docs/TODO.md §6, layer 2): computed from the definition, never
//! stored as the truth. **Overrides** (a GM sets AC 22) win over derived values and are
//! reported as such, so the UI can show which numbers were changed by hand.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::core::{Ability, Proficiency, Skill, ability_modifier};
use crate::creature::Creature;

/// Hand-set values that replace derived ones. Missing fields mean "use the derived value".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proficiency_bonus: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_class: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_points_max: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initiative: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passive_perception: Option<i32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub saves: BTreeMap<Ability, i32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skills: BTreeMap<Skill, i32>,
}

/// A derived number and whether an override set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stat {
    pub value: i32,
    /// True when the value comes from [`Overrides`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overridden: bool,
}

impl Stat {
    fn pick(derived: i32, overridden: Option<i32>) -> Stat {
        match overridden {
            Some(value) => Stat {
                value,
                overridden: true,
            },
            None => Stat {
                value: derived,
                overridden: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityValues {
    pub score: i32,
    pub modifier: i32,
}

/// A save or skill bonus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckValue {
    pub bonus: Stat,
    /// The proficiency that explains the bonus, or `None` when the declared number
    /// matches no standard one (`proficiency_bonus` × 0, ½, 1 or 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proficiency: Option<Proficiency>,
    /// Declared text that goes with it ("(+6 while in snake form)").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InitiativeValue {
    pub bonus: Stat,
    /// The 2024 initiative score: 10 + bonus (+5 with advantage).
    pub score: i32,
    pub advantage: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellcastingValue {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability: Option<Ability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dc: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_bonus: Option<i32>,
}

/// Everything computed from a [`Creature`] and its [`Overrides`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Derived {
    pub proficiency_bonus: Stat,
    pub abilities: BTreeMap<Ability, AbilityValues>,
    pub saves: BTreeMap<Ability, CheckValue>,
    pub skills: BTreeMap<Skill, CheckValue>,
    pub passive_perception: Stat,
    pub passive_investigation: i32,
    pub passive_insight: i32,
    pub initiative: InitiativeValue,
    /// The main AC (the first one listed), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_class: Option<Stat>,
    /// Maximum HP: the average unless overridden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_points_max: Option<Stat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_lair: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spellcasting: Vec<SpellcastingValue>,
}

/// Proficiency bonus when nothing else says: CR 0 creatures and creatures without a CR.
const DEFAULT_PROFICIENCY_BONUS: i32 = 2;

/// Computes the derived values. Declared numbers in the definition are used as given;
/// only missing ones are calculated.
pub fn derive(creature: &Creature, overrides: &Overrides) -> Derived {
    let scores = &creature.abilities;
    let declared_pb = creature.proficiency_bonus.or_else(|| {
        creature
            .challenge
            .as_ref()
            .and_then(|c| c.rating.proficiency_bonus())
    });
    let proficiency_bonus = Stat::pick(
        declared_pb.unwrap_or(DEFAULT_PROFICIENCY_BONUS),
        overrides.proficiency_bonus,
    );
    let pb = proficiency_bonus.value;

    let abilities = Ability::ALL
        .into_iter()
        .map(|a| {
            let score = scores.get(a);
            (
                a,
                AbilityValues {
                    score,
                    modifier: ability_modifier(score),
                },
            )
        })
        .collect();

    let check = |modifier: i32,
                 declared: Option<&crate::creature::Declared>,
                 overridden: Option<i32>|
     -> CheckValue {
        let bonus = declared.and_then(|d| d.bonus).unwrap_or(modifier);
        CheckValue {
            bonus: Stat::pick(bonus, overridden),
            proficiency: infer_proficiency(bonus - modifier, pb),
            note: declared.and_then(|d| d.note.clone()),
        }
    };

    let saves: BTreeMap<Ability, CheckValue> = Ability::ALL
        .into_iter()
        .map(|a| {
            (
                a,
                check(
                    scores.modifier(a),
                    creature.saves.get(&a),
                    overrides.saves.get(&a).copied(),
                ),
            )
        })
        .collect();

    let skills: BTreeMap<Skill, CheckValue> = Skill::ALL
        .into_iter()
        .map(|s| {
            (
                s,
                check(
                    scores.modifier(s.ability()),
                    creature.skills.get(&s),
                    overrides.skills.get(&s).copied(),
                ),
            )
        })
        .collect();

    let skill_bonus = |s: Skill| skills.get(&s).map_or(0, |c| c.bonus.value);
    let passive_perception = Stat::pick(
        creature
            .passive_perception
            .unwrap_or(10 + skill_bonus(Skill::Perception)),
        overrides.passive_perception,
    );

    let init = &creature.initiative;
    let initiative_bonus = Stat::pick(
        init.bonus
            .unwrap_or(scores.modifier(Ability::Dex) + init.proficiency * pb),
        overrides.initiative,
    );
    let initiative = InitiativeValue {
        bonus: initiative_bonus,
        score: 10 + initiative_bonus.value + if init.advantage { 5 } else { 0 },
        advantage: init.advantage,
    };

    let armor_class = creature
        .armor_class
        .iter()
        .find_map(|ac| ac.value)
        .map(|ac| Stat::pick(ac, overrides.armor_class))
        .or(overrides.armor_class.map(|ac| Stat::pick(ac, Some(ac))));
    let hit_points_max = creature
        .hit_points
        .average
        .or_else(|| {
            creature
                .hit_points
                .formula
                .as_deref()
                .and_then(|f| leiqvtt_model::dice::parse(f).ok())
                .and_then(|e| e.average_floor())
                .and_then(|a| i32::try_from(a).ok())
        })
        .map(|hp| Stat::pick(hp, overrides.hit_points_max))
        .or(overrides.hit_points_max.map(|hp| Stat::pick(hp, Some(hp))));

    let challenge = creature.challenge.as_ref();
    let spellcasting = creature
        .spellcasting
        .iter()
        .map(|s| {
            let modifier = s.ability.map(|a| scores.modifier(a));
            SpellcastingValue {
                name: s.name.clone(),
                ability: s.ability,
                save_dc: s.save_dc.or(modifier.map(|m| 8 + pb + m)),
                attack_bonus: s.attack_bonus.or(modifier.map(|m| pb + m)),
            }
        })
        .collect();

    Derived {
        proficiency_bonus,
        abilities,
        passive_investigation: 10 + skill_bonus(Skill::Investigation),
        passive_insight: 10 + skill_bonus(Skill::Insight),
        saves,
        skills,
        passive_perception,
        initiative,
        armor_class,
        hit_points_max,
        xp: challenge.and_then(|c| c.xp.or_else(|| c.rating.xp())),
        xp_lair: challenge.and_then(|c| c.xp_lair),
        spellcasting,
    }
}

/// Which proficiency explains `extra` (bonus minus ability modifier).
fn infer_proficiency(extra: i32, pb: i32) -> Option<Proficiency> {
    [
        Proficiency::None,
        Proficiency::Proficient,
        Proficiency::Expertise,
        Proficiency::Half,
    ]
    .into_iter()
    .find(|p| p.bonus(pb) == extra)
}
