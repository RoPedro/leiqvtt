//! A character's attacks and spells: the "Attacks & Spellcasting" box of the classic
//! sheet (docs/TODO.md §6, "Attacks and spells").
//!
//! An [`Action`] is stored on the sheet as the player set it up (or as it came from the
//! compendium): which ability it adds, whether the character is proficient, up to two
//! damage parts, a saving throw. The numbers shown and rolled (attack bonus, save DC,
//! damage formula) are computed here, once, for every sheet front end.
//!
//! Rolling takes an injected [`DiceRng`], so this module stays pure (AGENTS.md rule 6).

use std::collections::BTreeMap;

use leiqvtt_model::dice::{self, DiceError, DiceRng, Expr, Roll};
use serde::{Deserialize, Serialize};

use crate::checks::proficiency_bonus;
use crate::core::{Ability, DamageType};
use crate::creature::Creature;

/// Most actions one sheet holds.
pub const ACTIONS_MAX: usize = 200;
/// Damage parts per action: most attacks deal one type, a few two (Meteor Swarm).
pub const DAMAGE_PARTS_MAX: usize = 2;
/// Longest action name, in characters.
pub const ACTION_NAME_MAX: usize = 100;
/// Longest range, dice or save effect text, in characters.
pub const ACTION_SHORT_TEXT_MAX: usize = 100;
/// Longest description, in characters.
pub const ACTION_DESCRIPTION_MAX: usize = 20_000;
/// Largest flat bonus on an attack or damage part, either sign.
pub const ACTION_BONUS_MAX: i32 = 100;
/// Highest spell level (and spell slot).
pub const SPELL_LEVEL_MAX: i32 = 9;
/// Highest fixed save DC.
pub const SAVE_DC_MAX: i32 = 100;
/// Base save DC for spells: 8 + proficiency bonus + spellcasting modifier.
pub const SPELL_SAVE_DC_BASE: i32 = 8;

/// Which tab of the box an action is listed under.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    #[default]
    Attack,
    Spell,
}

/// The ability modifier an attack or damage part adds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityChoice {
    #[default]
    None,
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
    /// The better of Strength and Dexterity (finesse weapons).
    Finesse,
    /// The sheet's spellcasting ability.
    Spellcasting,
}

impl AbilityChoice {
    pub fn of(ability: Ability) -> AbilityChoice {
        match ability {
            Ability::Str => AbilityChoice::Str,
            Ability::Dex => AbilityChoice::Dex,
            Ability::Con => AbilityChoice::Con,
            Ability::Int => AbilityChoice::Int,
            Ability::Wis => AbilityChoice::Wis,
            Ability::Cha => AbilityChoice::Cha,
        }
    }
}

/// The attack roll: d20 + ability + proficiency (if proficient) + bonus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackRoll {
    pub ability: AbilityChoice,
    pub proficient: bool,
    /// Flat bonus, usually magic (+1 longsword).
    #[serde(default)]
    pub bonus: i32,
    /// A natural roll of this or higher is a critical hit (20; 19 for a Champion).
    #[serde(default = "default_crit")]
    pub crit_threshold: i32,
}

fn default_crit() -> i32 {
    20
}

/// Dice that replace the base dice from a character level on (cantrips: Fire Bolt
/// deals 2d10 from level 5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelDice {
    pub level: i32,
    pub dice: String,
}

/// One damage part: dice + ability + bonus, of one type.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamagePart {
    /// A dice expression (`1d8`, `2d6 + 1d4`); empty for flat damage.
    #[serde(default)]
    pub dice: String,
    #[serde(default)]
    pub ability: AbilityChoice,
    #[serde(default)]
    pub bonus: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_type: Option<DamageType>,
    /// Extra dice on a critical hit only, on top of the doubled dice (Savage Attacks).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crit_dice: String,
    /// Dice by character level (cantrips), lowest level first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level_dice: Vec<LevelDice>,
    /// Dice added for each spell slot level above the spell's level (Fireball: 1d6).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub upcast_dice: String,
}

/// Where a save DC comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum SaveDc {
    /// 8 + proficiency bonus + spellcasting modifier.
    #[default]
    Spellcasting,
    Fixed(i32),
}

/// A saving throw the targets make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionSave {
    pub ability: Ability,
    pub dc: SaveDc,
    /// A success takes half the damage (most damaging spells). Clients word it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub half_on_success: bool,
    /// Anything else a success or failure does, as the player wrote it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub effect: String,
}

/// An attack or spell on a sheet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub id: String,
    pub kind: ActionKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<AttackRoll>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage: Vec<DamagePart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save: Option<ActionSave>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub range: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Spells: 0 for a cantrip, 1–9 otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_level: Option<i32>,
    /// The compendium entry it was filled from (`item` / `spell` and key).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compendium: Option<CompendiumRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompendiumRef {
    pub kind: String,
    pub key: String,
}

/// Why an action was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("an action needs a name of 1 to {ACTION_NAME_MAX} characters")]
    Name,
    #[error("text too long")]
    TextTooLong,
    #[error("at most {DAMAGE_PARTS_MAX} damage parts")]
    TooManyDamageParts,
    #[error("bonuses go from -{ACTION_BONUS_MAX} to {ACTION_BONUS_MAX}")]
    Bonus,
    #[error("the critical range goes from 2 to 20")]
    CritThreshold,
    #[error("spell levels go from 0 to {SPELL_LEVEL_MAX}")]
    SpellLevel,
    #[error("save DCs go from 1 to {SAVE_DC_MAX}")]
    SaveDc,
    #[error("character levels for dice go from 1 to 100")]
    DiceLevel,
    #[error("dice {0:?}: {1}")]
    Dice(String, DiceError),
    #[error("a spell can't be cast with a slot below its level or above {SPELL_LEVEL_MAX}")]
    SlotLevel,
}

/// Checks an action before it is stored: limits, and every dice field parses.
pub fn validate(action: &Action) -> Result<(), ActionError> {
    let name = action.name.trim();
    if name.is_empty() || name.chars().count() > ACTION_NAME_MAX {
        return Err(ActionError::Name);
    }
    if action.range.chars().count() > ACTION_SHORT_TEXT_MAX
        || action.description.chars().count() > ACTION_DESCRIPTION_MAX
        || action
            .save
            .as_ref()
            .is_some_and(|s| s.effect.chars().count() > ACTION_SHORT_TEXT_MAX)
    {
        return Err(ActionError::TextTooLong);
    }
    if action.damage.len() > DAMAGE_PARTS_MAX {
        return Err(ActionError::TooManyDamageParts);
    }
    let bonus_ok = |b: i32| (-ACTION_BONUS_MAX..=ACTION_BONUS_MAX).contains(&b);
    if let Some(attack) = &action.attack {
        if !bonus_ok(attack.bonus) {
            return Err(ActionError::Bonus);
        }
        if !(2..=20).contains(&attack.crit_threshold) {
            return Err(ActionError::CritThreshold);
        }
    }
    if action
        .spell_level
        .is_some_and(|l| !(0..=SPELL_LEVEL_MAX).contains(&l))
    {
        return Err(ActionError::SpellLevel);
    }
    if let Some(ActionSave {
        dc: SaveDc::Fixed(dc),
        ..
    }) = &action.save
        && !(1..=SAVE_DC_MAX).contains(dc)
    {
        return Err(ActionError::SaveDc);
    }
    for part in &action.damage {
        if !bonus_ok(part.bonus) {
            return Err(ActionError::Bonus);
        }
        for dice in [&part.dice, &part.crit_dice, &part.upcast_dice]
            .into_iter()
            .chain(part.level_dice.iter().map(|l| &l.dice))
        {
            if dice.chars().count() > ACTION_SHORT_TEXT_MAX {
                return Err(ActionError::TextTooLong);
            }
            if !dice.trim().is_empty() {
                dice::parse(dice).map_err(|e| ActionError::Dice(dice.clone(), e))?;
            }
        }
        if part
            .level_dice
            .iter()
            .any(|l| !(1..=100).contains(&l.level))
        {
            return Err(ActionError::DiceLevel);
        }
    }
    Ok(())
}

/// The modifier an [`AbilityChoice`] adds for this creature.
pub fn ability_value(creature: &Creature, choice: AbilityChoice) -> i32 {
    let modifier = |a: Ability| creature.abilities.modifier(a);
    match choice {
        AbilityChoice::None => 0,
        AbilityChoice::Str => modifier(Ability::Str),
        AbilityChoice::Dex => modifier(Ability::Dex),
        AbilityChoice::Con => modifier(Ability::Con),
        AbilityChoice::Int => modifier(Ability::Int),
        AbilityChoice::Wis => modifier(Ability::Wis),
        AbilityChoice::Cha => modifier(Ability::Cha),
        AbilityChoice::Finesse => modifier(Ability::Str).max(modifier(Ability::Dex)),
        AbilityChoice::Spellcasting => creature.spellcasting_ability.map_or(0, modifier),
    }
}

/// Spell save DC: 8 + proficiency bonus + spellcasting modifier (0 when none is set).
pub fn spell_save_dc(creature: &Creature) -> i32 {
    SPELL_SAVE_DC_BASE + spell_attack_bonus(creature)
}

/// Spell attack bonus: proficiency bonus + spellcasting modifier.
pub fn spell_attack_bonus(creature: &Creature) -> i32 {
    proficiency_bonus(creature) + ability_value(creature, AbilityChoice::Spellcasting)
}

/// What the attack roll adds to the d20.
pub fn attack_bonus(creature: &Creature, attack: &AttackRoll) -> i32 {
    let proficiency = if attack.proficient {
        proficiency_bonus(creature)
    } else {
        0
    };
    ability_value(creature, attack.ability) + proficiency + attack.bonus
}

/// The DC targets roll against.
pub fn save_dc(creature: &Creature, save: &ActionSave) -> i32 {
    match save.dc {
        SaveDc::Spellcasting => spell_save_dc(creature),
        SaveDc::Fixed(dc) => dc,
    }
}

/// How an action is being rolled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cast {
    /// The spell slot used; `None` casts at the spell's own level.
    pub slot_level: Option<i32>,
    pub critical: bool,
}

/// The slot an action is cast with: the requested one for a leveled spell (at least the
/// spell's level), nothing for anything else.
pub fn slot_level(action: &Action, requested: Option<i32>) -> Result<Option<i32>, ActionError> {
    match (action.spell_level, requested) {
        (Some(level), Some(slot)) if level >= 1 => {
            if (level..=SPELL_LEVEL_MAX).contains(&slot) {
                Ok(Some(slot))
            } else {
                Err(ActionError::SlotLevel)
            }
        }
        (Some(level), None) if level >= 1 => Ok(Some(level)),
        _ => Ok(None),
    }
}

/// The dice a part rolls at this character level, before slots and crits.
fn base_dice<'a>(creature: &Creature, part: &'a DamagePart) -> &'a str {
    let level = creature.level.unwrap_or(1);
    part.level_dice
        .iter()
        .filter(|l| l.level <= level)
        .max_by_key(|l| l.level)
        .map_or(part.dice.as_str(), |l| l.dice.as_str())
}

fn parse_or_zero(text: &str) -> Result<Expr, ActionError> {
    if text.trim().is_empty() {
        Ok(Expr::Number(0))
    } else {
        dice::parse(text).map_err(|e| ActionError::Dice(text.to_owned(), e))
    }
}

fn add(a: Expr, b: Expr) -> Expr {
    match (a.constant(), b.constant()) {
        (Some(0), _) => b,
        (_, Some(0)) => a,
        _ => Expr::Add(Box::new(a), Box::new(b)),
    }
}

/// The damage formula of one part: the level's dice, plus the upcast dice per slot
/// level above the spell's, doubled on a critical hit (dice only) plus the crit dice,
/// plus the ability modifier and the flat bonus. Printed and parsed back, so the dice
/// limits apply to the result.
pub fn damage_formula(
    creature: &Creature,
    action: &Action,
    part: &DamagePart,
    cast: Cast,
) -> Result<Expr, ActionError> {
    let mut dice = parse_or_zero(base_dice(creature, part))?;
    if let (Some(spell), Some(slot)) = (action.spell_level, cast.slot_level)
        && slot > spell
        && !part.upcast_dice.trim().is_empty()
    {
        let per_level = parse_or_zero(&part.upcast_dice)?;
        dice = add(dice, per_level.repeat(slot.abs_diff(spell)));
    }
    if cast.critical {
        dice = add(dice.multiply_dice(2), parse_or_zero(&part.crit_dice)?);
    }
    let flat = ability_value(creature, part.ability) + part.bonus;
    let expr = match flat {
        0 => dice,
        n if n < 0 && dice.constant() != Some(0) => {
            Expr::Sub(Box::new(dice), Box::new(Expr::Number(-i64::from(n))))
        }
        n => add(dice, Expr::Number(i64::from(n))),
    };
    let printed = expr.to_string();
    dice::parse(&printed).map_err(|e| ActionError::Dice(printed, e))
}

/// One action's numbers as the sheet shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionLine {
    pub attack_bonus: Option<i32>,
    pub save_dc: Option<i32>,
    /// Each part's formula at the spell's own level, not critical; `None` if it doesn't
    /// parse (a stored action from before a rule change).
    pub damage: Vec<Option<String>>,
}

pub fn action_line(creature: &Creature, action: &Action) -> ActionLine {
    let cast = Cast {
        slot_level: slot_level(action, None).ok().flatten(),
        critical: false,
    };
    ActionLine {
        attack_bonus: action.attack.as_ref().map(|a| attack_bonus(creature, a)),
        save_dc: action.save.as_ref().map(|s| save_dc(creature, s)),
        damage: action
            .damage
            .iter()
            .map(|part| {
                damage_formula(creature, action, part, cast)
                    .ok()
                    .map(|e| e.to_string())
            })
            .collect(),
    }
}

/// The d20 of an attack roll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackOutcome {
    pub natural: u32,
    pub bonus: i32,
    pub total: i64,
    pub critical: bool,
    /// A natural 1: always a miss.
    pub fumble: bool,
}

/// One rolled damage part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageOutcome {
    pub formula: String,
    pub damage_type: Option<DamageType>,
    pub roll: Roll,
}

/// Rolls the attack: d20 + bonus, critical from the action's threshold.
pub fn roll_attack(
    creature: &Creature,
    attack: &AttackRoll,
    rng: &mut dyn DiceRng,
) -> AttackOutcome {
    let natural = rng.roll_die(20).clamp(1, 20);
    let bonus = attack_bonus(creature, attack);
    let threshold = u32::try_from(attack.crit_threshold.clamp(2, 20)).unwrap_or(20);
    AttackOutcome {
        natural,
        bonus,
        total: i64::from(natural) + i64::from(bonus),
        critical: natural >= threshold,
        fumble: natural == 1,
    }
}

/// Rolls every damage part.
pub fn roll_damage(
    creature: &Creature,
    action: &Action,
    cast: Cast,
    rng: &mut dyn DiceRng,
) -> Result<Vec<DamageOutcome>, ActionError> {
    action
        .damage
        .iter()
        .map(|part| {
            let expr = damage_formula(creature, action, part, cast)?;
            Ok(DamageOutcome {
                formula: expr.to_string(),
                damage_type: part.damage_type,
                roll: expr.roll(rng),
            })
        })
        .collect()
}

/// Dice by character level, from 5etools `scalingLevelDice.scaling` (`{"1": "1d10",
/// "5": "2d10"}`), lowest first.
pub fn level_dice_from(scaling: &BTreeMap<i32, String>) -> Vec<LevelDice> {
    scaling
        .iter()
        .map(|(level, dice)| LevelDice {
            level: *level,
            dice: dice.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the given values in order, then repeats the last.
    struct Fixed(Vec<u32>, usize);

    impl DiceRng for Fixed {
        fn roll_die(&mut self, _sides: u32) -> u32 {
            let value = self.0[self.1.min(self.0.len() - 1)];
            self.1 += 1;
            value
        }
    }

    fn fighter() -> Creature {
        let mut c = Creature::character("Ana");
        c.level = Some(5); // proficiency +3
        c.abilities.set(Ability::Str, 16); // +3
        c.abilities.set(Ability::Dex, 18); // +4
        c.abilities.set(Ability::Int, 14); // +2
        c
    }

    fn longsword() -> Action {
        Action {
            id: "a".into(),
            kind: ActionKind::Attack,
            name: "Longsword".into(),
            attack: Some(AttackRoll {
                ability: AbilityChoice::Str,
                proficient: true,
                bonus: 1,
                crit_threshold: 19,
            }),
            damage: vec![DamagePart {
                dice: "1d8".into(),
                ability: AbilityChoice::Str,
                bonus: 1,
                damage_type: Some(DamageType::Slashing),
                crit_dice: "1d8".into(),
                ..DamagePart::default()
            }],
            ..Action::default()
        }
    }

    #[test]
    fn attack_and_damage_lines() {
        let c = fighter();
        let line = action_line(&c, &longsword());
        assert_eq!(line.attack_bonus, Some(3 + 3 + 1));
        assert_eq!(line.damage, [Some("1d8 + 4".to_owned())]);
        let mut finesse = longsword();
        if let Some(a) = finesse.attack.as_mut() {
            a.ability = AbilityChoice::Finesse;
            a.proficient = false;
        }
        assert_eq!(action_line(&c, &finesse).attack_bonus, Some(4 + 1));
    }

    #[test]
    fn critical_doubles_dice_and_adds_crit_dice() {
        let c = fighter();
        let sword = longsword();
        let crit = Cast {
            critical: true,
            ..Cast::default()
        };
        let formula = damage_formula(&c, &sword, &sword.damage[0], crit).unwrap();
        assert_eq!(formula.to_string(), "2d8 + 1d8 + 4");

        let attack = sword.attack.as_ref().unwrap();
        let roll = roll_attack(&c, attack, &mut Fixed(vec![19], 0));
        assert!(roll.critical && !roll.fumble);
        assert_eq!(roll.total, 19 + 7);
        let roll = roll_attack(&c, attack, &mut Fixed(vec![18], 0));
        assert!(!roll.critical);
        assert!(roll_attack(&c, attack, &mut Fixed(vec![1], 0)).fumble);

        let damage = roll_damage(&c, &sword, crit, &mut Fixed(vec![8, 7, 6], 0)).unwrap();
        assert_eq!(damage[0].roll.total, 8 + 7 + 6 + 4);
        assert_eq!(damage[0].damage_type, Some(DamageType::Slashing));
    }

    #[test]
    fn cantrips_scale_with_level_and_spells_with_slots() {
        let mut c = fighter();
        c.spellcasting_ability = Some(Ability::Int);
        let fire_bolt = Action {
            kind: ActionKind::Spell,
            name: "Fire Bolt".into(),
            spell_level: Some(0),
            attack: Some(AttackRoll {
                ability: AbilityChoice::Spellcasting,
                proficient: true,
                bonus: 0,
                crit_threshold: 20,
            }),
            damage: vec![DamagePart {
                dice: "1d10".into(),
                level_dice: level_dice_from(&BTreeMap::from([
                    (1, "1d10".to_owned()),
                    (5, "2d10".to_owned()),
                    (11, "3d10".to_owned()),
                ])),
                damage_type: Some(DamageType::Fire),
                ..DamagePart::default()
            }],
            ..Action::default()
        };
        let line = action_line(&c, &fire_bolt);
        assert_eq!(line.attack_bonus, Some(3 + 2));
        assert_eq!(line.damage, [Some("2d10".to_owned())]);
        c.level = Some(4);
        assert_eq!(
            action_line(&c, &fire_bolt).damage,
            [Some("1d10".to_owned())]
        );

        let fireball = Action {
            kind: ActionKind::Spell,
            name: "Fireball".into(),
            spell_level: Some(3),
            save: Some(ActionSave {
                ability: Ability::Dex,
                dc: SaveDc::Spellcasting,
                half_on_success: true,
                effect: String::new(),
            }),
            damage: vec![DamagePart {
                dice: "8d6".into(),
                upcast_dice: "1d6".into(),
                damage_type: Some(DamageType::Fire),
                ..DamagePart::default()
            }],
            ..Action::default()
        };
        // Level 4: proficiency +2, Int +2.
        assert_eq!(action_line(&c, &fireball).save_dc, Some(8 + 2 + 2));
        let at = |slot| {
            let cast = Cast {
                slot_level: slot_level(&fireball, Some(slot)).unwrap(),
                critical: false,
            };
            damage_formula(&c, &fireball, &fireball.damage[0], cast)
                .unwrap()
                .to_string()
        };
        assert_eq!(at(3), "8d6");
        assert_eq!(at(5), "8d6 + 2d6");
        assert_eq!(slot_level(&fireball, Some(2)), Err(ActionError::SlotLevel));
        assert_eq!(slot_level(&fireball, Some(10)), Err(ActionError::SlotLevel));
        assert_eq!(slot_level(&fireball, None), Ok(Some(3)));
        assert_eq!(slot_level(&fire_bolt, Some(5)), Ok(None));
    }

    #[test]
    fn negative_modifiers_and_flat_damage() {
        let mut c = Creature::character("Weak");
        c.abilities.set(Ability::Str, 8); // -1
        let action = Action {
            name: "Club".into(),
            damage: vec![
                DamagePart {
                    dice: "1d4".into(),
                    ability: AbilityChoice::Str,
                    ..DamagePart::default()
                },
                DamagePart {
                    bonus: 3,
                    ..DamagePart::default()
                },
            ],
            ..Action::default()
        };
        assert_eq!(
            action_line(&c, &action).damage,
            [Some("1d4 - 1".to_owned()), Some("3".to_owned())]
        );
    }

    #[test]
    fn validation() {
        assert_eq!(validate(&longsword()), Ok(()));
        let broken = |f: &dyn Fn(&mut Action)| {
            let mut a = longsword();
            f(&mut a);
            validate(&a)
        };
        assert_eq!(broken(&|a| a.name = "  ".into()), Err(ActionError::Name));
        assert!(matches!(
            broken(&|a| a.damage[0].dice = "1d".into()),
            Err(ActionError::Dice(..))
        ));
        assert!(matches!(
            broken(&|a| a.damage[0].crit_dice = "x".into()),
            Err(ActionError::Dice(..))
        ));
        assert_eq!(
            broken(&|a| a.damage = vec![DamagePart::default(); 3]),
            Err(ActionError::TooManyDamageParts)
        );
        assert_eq!(
            broken(&|a| a.attack.as_mut().unwrap().crit_threshold = 1),
            Err(ActionError::CritThreshold)
        );
        assert_eq!(
            broken(&|a| a.attack.as_mut().unwrap().bonus = 101),
            Err(ActionError::Bonus)
        );
        assert_eq!(
            broken(&|a| a.spell_level = Some(10)),
            Err(ActionError::SpellLevel)
        );
        assert_eq!(
            broken(&|a| a.save = Some(ActionSave {
                ability: Ability::Dex,
                dc: SaveDc::Fixed(0),
                half_on_success: false,
                effect: String::new(),
            })),
            Err(ActionError::SaveDc)
        );
    }

    #[test]
    fn stored_json_is_small_and_reads_back() {
        let sword = longsword();
        let value = serde_json::to_value(&sword).unwrap();
        assert_eq!(value["attack"]["ability"], "str");
        assert!(value.get("range").is_none());
        assert_eq!(serde_json::from_value::<Action>(value).unwrap(), sword);
        let save: ActionSave =
            serde_json::from_str(r#"{"ability": "dex", "dc": {"type": "fixed", "data": 13}}"#)
                .unwrap();
        assert_eq!(save.dc, SaveDc::Fixed(13));
    }
}
