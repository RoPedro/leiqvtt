//! Saving throws and skill checks, and the **one** proficiency check every sheet uses
//! (docs/TODO.md §6, "Two sheet front ends, one backend").
//!
//! A roll is d20 + the ability modifier + the proficiency the creature has in it
//! (none, half, proficient or expertise) times the proficiency bonus.

use serde::{Deserialize, Serialize};

use crate::core::{
    Ability, Proficiency, Skill, clamp_proficiency_bonus, proficiency_bonus_for_level,
};
use crate::creature::{Creature, Declared};

/// Proficiency bonus when nothing else says: CR 0 creatures and creatures without a CR
/// or level.
pub const DEFAULT_PROFICIENCY_BONUS: i32 = 2;

/// What a proficiency applies to. Weapons, armor and tools join later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ProficiencyTarget {
    Save(Ability),
    Skill(Skill),
}

impl ProficiencyTarget {
    /// The ability the roll adds.
    pub fn ability(self) -> Ability {
        match self {
            ProficiencyTarget::Save(ability) => ability,
            ProficiencyTarget::Skill(skill) => skill.ability(),
        }
    }
}

/// The creature's proficiency bonus before overrides: declared, else from its level
/// (PCs), else from its CR (NPCs), else +2. Always within 0–20.
pub fn proficiency_bonus(creature: &Creature) -> i32 {
    let bonus = creature
        .proficiency_bonus
        .or_else(|| creature.level.map(proficiency_bonus_for_level))
        .or_else(|| {
            creature
                .challenge
                .as_ref()
                .and_then(|c| c.rating.proficiency_bonus())
        })
        .unwrap_or(DEFAULT_PROFICIENCY_BONUS);
    clamp_proficiency_bonus(bonus)
}

/// A save or skill as the definition gives it.
fn declared(creature: &Creature, target: ProficiencyTarget) -> Option<&Declared> {
    match target {
        ProficiencyTarget::Save(ability) => creature.saves.get(&ability),
        ProficiencyTarget::Skill(skill) => creature.skills.get(&skill),
    }
}

/// How proficient the creature is in `target`: the proficiency chosen on the sheet
/// (PCs), or, for a stat block's declared bonus (NPCs), the one that explains it.
/// `None` only when a declared bonus matches no standard proficiency.
pub fn check_proficiency(
    creature: &Creature,
    target: ProficiencyTarget,
    proficiency_bonus: i32,
) -> Option<Proficiency> {
    if let Some(bonus) = declared(creature, target).and_then(|d| d.bonus) {
        let modifier = creature.abilities.modifier(target.ability());
        return infer_proficiency(bonus - modifier, proficiency_bonus);
    }
    let chosen = match target {
        ProficiencyTarget::Save(ability) => creature.save_proficiencies.get(&ability),
        ProficiencyTarget::Skill(skill) => creature.skill_proficiencies.get(&skill),
    };
    Some(chosen.copied().unwrap_or_default())
}

/// The bonus added to the d20: a declared number as given, otherwise the ability
/// modifier plus the proficiency bonus times the creature's proficiency.
pub fn check_bonus(creature: &Creature, target: ProficiencyTarget, proficiency_bonus: i32) -> i32 {
    if let Some(bonus) = declared(creature, target).and_then(|d| d.bonus) {
        return bonus;
    }
    let modifier = creature.abilities.modifier(target.ability());
    let proficiency = check_proficiency(creature, target, proficiency_bonus).unwrap_or_default();
    modifier + proficiency.bonus(proficiency_bonus)
}

/// The dice formula for a d20 roll with this bonus, in the dice parser's normal form:
/// `1d20 + 5`, `1d20 - 1`, `1d20`.
pub fn d20_formula(bonus: i32) -> String {
    match bonus {
        0 => "1d20".to_owned(),
        b if b > 0 => format!("1d20 + {b}"),
        b => format!("1d20 - {}", -b),
    }
}

/// The proficiency whose bonus is exactly `extra`, if any.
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::derive::{Overrides, derive};

    /// A level 5 PC: Str 16, Dex 14, Con 12, Int 10, Wis 8, Cha 13. Proficient in Strength
    /// and Constitution saves and Athletics, expertise in Stealth.
    fn fighter() -> Creature {
        serde_json::from_value(json!({
            "name": "Test Fighter",
            "size": ["medium"],
            "creature_type": {"kinds": ["humanoid"]},
            "armor_class": [],
            "hit_points": {},
            "speed": {},
            "initiative": {},
            "abilities": {"str": 16, "dex": 14, "con": 12, "int": 10, "wis": 8, "cha": 13},
            "level": 5,
            "save_proficiencies": {"str": "proficient", "con": "proficient"},
            "skill_proficiencies": {"athletics": "proficient", "stealth": "expertise"}
        }))
        .unwrap()
    }

    #[test]
    fn saves_add_the_proficiency_bonus_only_when_proficient() {
        let pc = fighter();
        let pb = proficiency_bonus(&pc);
        assert_eq!(pb, 3);
        let save = |a| ProficiencyTarget::Save(a);
        assert_eq!(check_bonus(&pc, save(Ability::Str), pb), 6);
        assert_eq!(check_bonus(&pc, save(Ability::Con), pb), 4);
        assert_eq!(check_bonus(&pc, save(Ability::Dex), pb), 2);
        assert_eq!(check_bonus(&pc, save(Ability::Wis), pb), -1);
        assert_eq!(
            check_proficiency(&pc, save(Ability::Str), pb),
            Some(Proficiency::Proficient)
        );
        assert_eq!(
            check_proficiency(&pc, save(Ability::Dex), pb),
            Some(Proficiency::None)
        );
    }

    #[test]
    fn skills_use_their_ability_and_proficiency() {
        let pc = fighter();
        let skill = |s| ProficiencyTarget::Skill(s);
        assert_eq!(check_bonus(&pc, skill(Skill::Athletics), 3), 6); // Str +3, PB +3
        assert_eq!(check_bonus(&pc, skill(Skill::Stealth), 3), 8); // Dex +2, PB ×2
        assert_eq!(check_bonus(&pc, skill(Skill::Acrobatics), 3), 2); // Dex, not proficient
        assert_eq!(check_bonus(&pc, skill(Skill::Perception), 3), -1); // Wis −1
        assert_eq!(check_bonus(&pc, skill(Skill::Persuasion), 3), 1); // Cha +1
        assert_eq!(
            check_proficiency(&pc, skill(Skill::Stealth), 3),
            Some(Proficiency::Expertise)
        );
    }

    #[test]
    fn derived_sheet_uses_the_same_checks() {
        let pc = fighter();
        let derived = derive(&pc, &Overrides::default());
        assert_eq!(derived.proficiency_bonus.value, 3);
        assert_eq!(derived.saves[&Ability::Str].bonus.value, 6);
        assert_eq!(
            derived.saves[&Ability::Str].proficiency,
            Some(Proficiency::Proficient)
        );
        assert_eq!(derived.skills[&Skill::Stealth].bonus.value, 8);
        assert_eq!(derived.skills[&Skill::Perception].bonus.value, -1);
        assert_eq!(derived.passive_perception.value, 9);
        for skill in Skill::ALL {
            let target = ProficiencyTarget::Skill(skill);
            assert_eq!(
                derived.skills[&skill].bonus.value,
                check_bonus(&pc, target, 3),
                "{skill:?}"
            );
        }
    }

    #[test]
    fn proficiency_bonus_follows_level_and_stays_within_20() {
        let mut pc = fighter();
        pc.level = Some(20);
        assert_eq!(proficiency_bonus(&pc), 6);
        pc.level = Some(200);
        assert_eq!(proficiency_bonus(&pc), 20);
        pc.proficiency_bonus = Some(25);
        assert_eq!(proficiency_bonus(&pc), 20);
        pc.proficiency_bonus = None;
        let overrides = Overrides {
            proficiency_bonus: Some(30),
            ..Overrides::default()
        };
        let derived = derive(&pc, &overrides);
        assert_eq!(derived.proficiency_bonus.value, 20);
        assert!(derived.proficiency_bonus.overridden);
        // A save with proficiency uses the capped bonus: Str +3, PB +20.
        assert_eq!(derived.saves[&Ability::Str].bonus.value, 23);
    }

    #[test]
    fn scores_outside_0_to_30_count_as_the_limit() {
        let mut pc = fighter();
        pc.abilities.str = 40;
        pc.abilities.dex = -4;
        let derived = derive(&pc, &Overrides::default());
        assert_eq!(derived.abilities[&Ability::Str].score, 30);
        assert_eq!(derived.abilities[&Ability::Str].modifier, 10);
        assert_eq!(derived.abilities[&Ability::Dex].modifier, -5);
        assert_eq!(derived.saves[&Ability::Str].bonus.value, 13);
    }

    #[test]
    fn d20_formulas() {
        assert_eq!(d20_formula(5), "1d20 + 5");
        assert_eq!(d20_formula(-1), "1d20 - 1");
        assert_eq!(d20_formula(0), "1d20");
        for bonus in [-5, 0, 3, 50] {
            assert!(leiqvtt_model::dice::parse(&d20_formula(bonus)).is_ok());
        }
    }
}
