//! The basic vocabulary of 5e: abilities, skills, proficiency, sizes, damage types,
//! conditions and challenge ratings. Values serialize as stable codes; clients translate
//! them (AGENTS.md rule 12).

use serde::{Deserialize, Serialize};

/// The six abilities, serialized as `str`, `dex`, …
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

impl Ability {
    pub const ALL: [Ability; 6] = [
        Ability::Str,
        Ability::Dex,
        Ability::Con,
        Ability::Int,
        Ability::Wis,
        Ability::Cha,
    ];

    /// The 5etools code (`str`, `dex`, …), which is also the wire code.
    pub fn code(self) -> &'static str {
        match self {
            Ability::Str => "str",
            Ability::Dex => "dex",
            Ability::Con => "con",
            Ability::Int => "int",
            Ability::Wis => "wis",
            Ability::Cha => "cha",
        }
    }

    /// Accepts codes (`dex`) and full English names (`Dexterity`), any case.
    pub fn parse(text: &str) -> Option<Ability> {
        let lower = text.trim().to_ascii_lowercase();
        Ability::ALL
            .into_iter()
            .find(|a| lower == a.code() || lower == a.english())
    }

    fn english(self) -> &'static str {
        match self {
            Ability::Str => "strength",
            Ability::Dex => "dexterity",
            Ability::Con => "constitution",
            Ability::Int => "intelligence",
            Ability::Wis => "wisdom",
            Ability::Cha => "charisma",
        }
    }
}

/// The lowest ability score a sheet accepts.
pub const ABILITY_SCORE_MIN: i32 = 0;
/// The highest ability score a sheet accepts.
pub const ABILITY_SCORE_MAX: i32 = 30;

/// Keeps a score within [`ABILITY_SCORE_MIN`]..=[`ABILITY_SCORE_MAX`].
pub fn clamp_ability_score(score: i32) -> i32 {
    score.clamp(ABILITY_SCORE_MIN, ABILITY_SCORE_MAX)
}

/// The ability modifier: (score − 10) / 2, rounded down. Every two points are one more
/// (or one less): 0 → −5, 10 → +0, 20 → +5, 30 → +10.
pub fn ability_modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// The highest proficiency bonus a sheet accepts (room for homebrew past level 20).
pub const PROFICIENCY_BONUS_MAX: i32 = 20;

/// Keeps a proficiency bonus within 0..=[`PROFICIENCY_BONUS_MAX`].
pub fn clamp_proficiency_bonus(bonus: i32) -> i32 {
    bonus.clamp(0, PROFICIENCY_BONUS_MAX)
}

/// The proficiency bonus for a character level: +2 at level 1, one more at levels 5, 9,
/// 13 and 17. Past level 20 (homebrew) it keeps rising every four levels, up to
/// [`PROFICIENCY_BONUS_MAX`]. Levels below 1 count as level 1.
pub fn proficiency_bonus_for_level(level: i32) -> i32 {
    clamp_proficiency_bonus(2 + (level.max(1) - 1) / 4)
}

/// The six ability scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityScores {
    pub str: i32,
    pub dex: i32,
    pub con: i32,
    pub int: i32,
    pub wis: i32,
    pub cha: i32,
}

impl Default for AbilityScores {
    fn default() -> Self {
        Self {
            str: 10,
            dex: 10,
            con: 10,
            int: 10,
            wis: 10,
            cha: 10,
        }
    }
}

impl AbilityScores {
    /// The score, kept within 0–30 even if a stored sheet holds something else.
    pub fn get(&self, ability: Ability) -> i32 {
        clamp_ability_score(match ability {
            Ability::Str => self.str,
            Ability::Dex => self.dex,
            Ability::Con => self.con,
            Ability::Int => self.int,
            Ability::Wis => self.wis,
            Ability::Cha => self.cha,
        })
    }

    /// Sets a score, kept within 0–30.
    pub fn set(&mut self, ability: Ability, score: i32) {
        let score = clamp_ability_score(score);
        match ability {
            Ability::Str => self.str = score,
            Ability::Dex => self.dex = score,
            Ability::Con => self.con = score,
            Ability::Int => self.int = score,
            Ability::Wis => self.wis = score,
            Ability::Cha => self.cha = score,
        }
    }

    pub fn modifier(&self, ability: Ability) -> i32 {
        ability_modifier(self.get(ability))
    }
}

/// The 18 skills, serialized in snake_case (`animal_handling`, `sleight_of_hand`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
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

impl Skill {
    pub const ALL: [Skill; 18] = [
        Skill::Acrobatics,
        Skill::AnimalHandling,
        Skill::Arcana,
        Skill::Athletics,
        Skill::Deception,
        Skill::History,
        Skill::Insight,
        Skill::Intimidation,
        Skill::Investigation,
        Skill::Medicine,
        Skill::Nature,
        Skill::Perception,
        Skill::Performance,
        Skill::Persuasion,
        Skill::Religion,
        Skill::SleightOfHand,
        Skill::Stealth,
        Skill::Survival,
    ];

    pub fn ability(self) -> Ability {
        match self {
            Skill::Athletics => Ability::Str,
            Skill::Acrobatics | Skill::SleightOfHand | Skill::Stealth => Ability::Dex,
            Skill::Arcana
            | Skill::History
            | Skill::Investigation
            | Skill::Nature
            | Skill::Religion => Ability::Int,
            Skill::AnimalHandling
            | Skill::Insight
            | Skill::Medicine
            | Skill::Perception
            | Skill::Survival => Ability::Wis,
            Skill::Deception | Skill::Intimidation | Skill::Performance | Skill::Persuasion => {
                Ability::Cha
            }
        }
    }

    /// The 5etools name (`animal handling`, `sleight of hand`).
    pub fn fivetools_name(self) -> &'static str {
        match self {
            Skill::Acrobatics => "acrobatics",
            Skill::AnimalHandling => "animal handling",
            Skill::Arcana => "arcana",
            Skill::Athletics => "athletics",
            Skill::Deception => "deception",
            Skill::History => "history",
            Skill::Insight => "insight",
            Skill::Intimidation => "intimidation",
            Skill::Investigation => "investigation",
            Skill::Medicine => "medicine",
            Skill::Nature => "nature",
            Skill::Perception => "perception",
            Skill::Performance => "performance",
            Skill::Persuasion => "persuasion",
            Skill::Religion => "religion",
            Skill::SleightOfHand => "sleight of hand",
            Skill::Stealth => "stealth",
            Skill::Survival => "survival",
        }
    }

    /// Accepts 5etools names (`sleight of hand`) and wire codes (`sleight_of_hand`).
    pub fn parse(text: &str) -> Option<Skill> {
        let lower = text.trim().to_ascii_lowercase().replace('_', " ");
        Skill::ALL.into_iter().find(|s| s.fivetools_name() == lower)
    }
}

/// How proficient a creature is in a save or skill.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proficiency {
    #[default]
    None,
    /// Half the proficiency bonus, rounded down (Jack of All Trades).
    Half,
    Proficient,
    /// Twice the proficiency bonus.
    Expertise,
}

impl Proficiency {
    /// The bonus this proficiency adds for a given proficiency bonus.
    pub fn bonus(self, proficiency_bonus: i32) -> i32 {
        match self {
            Proficiency::None => 0,
            Proficiency::Half => proficiency_bonus.div_euclid(2),
            Proficiency::Proficient => proficiency_bonus,
            Proficiency::Expertise => proficiency_bonus * 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
    Gargantuan,
}

impl Size {
    /// From the 5etools letter (`T`, `S`, `M`, `L`, `H`, `G`).
    pub fn from_code(code: &str) -> Option<Size> {
        Some(match code.trim() {
            "T" => Size::Tiny,
            "S" => Size::Small,
            "M" => Size::Medium,
            "L" => Size::Large,
            "H" => Size::Huge,
            "G" => Size::Gargantuan,
            _ => return None,
        })
    }

    /// Squares the creature occupies on a side (Tiny and Small share one square).
    pub fn squares(self) -> u32 {
        match self {
            Size::Tiny | Size::Small | Size::Medium => 1,
            Size::Large => 2,
            Size::Huge => 3,
            Size::Gargantuan => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageType {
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

impl DamageType {
    pub const ALL: [DamageType; 13] = [
        DamageType::Acid,
        DamageType::Bludgeoning,
        DamageType::Cold,
        DamageType::Fire,
        DamageType::Force,
        DamageType::Lightning,
        DamageType::Necrotic,
        DamageType::Piercing,
        DamageType::Poison,
        DamageType::Psychic,
        DamageType::Radiant,
        DamageType::Slashing,
        DamageType::Thunder,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DamageType::Acid => "acid",
            DamageType::Bludgeoning => "bludgeoning",
            DamageType::Cold => "cold",
            DamageType::Fire => "fire",
            DamageType::Force => "force",
            DamageType::Lightning => "lightning",
            DamageType::Necrotic => "necrotic",
            DamageType::Piercing => "piercing",
            DamageType::Poison => "poison",
            DamageType::Psychic => "psychic",
            DamageType::Radiant => "radiant",
            DamageType::Slashing => "slashing",
            DamageType::Thunder => "thunder",
        }
    }

    /// Accepts the English name in any case (`Force`, `necrotic`).
    pub fn parse(text: &str) -> Option<DamageType> {
        let lower = text.trim().to_ascii_lowercase();
        DamageType::ALL.into_iter().find(|d| d.name() == lower)
    }
}

/// Conditions (2014 and 2024 share the list; `exhaustion` works differently per edition).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Blinded,
    Charmed,
    Deafened,
    Exhaustion,
    Frightened,
    Grappled,
    Incapacitated,
    Invisible,
    Paralyzed,
    Petrified,
    Poisoned,
    Prone,
    Restrained,
    Stunned,
    Unconscious,
}

impl Condition {
    pub const ALL: [Condition; 15] = [
        Condition::Blinded,
        Condition::Charmed,
        Condition::Deafened,
        Condition::Exhaustion,
        Condition::Frightened,
        Condition::Grappled,
        Condition::Incapacitated,
        Condition::Invisible,
        Condition::Paralyzed,
        Condition::Petrified,
        Condition::Poisoned,
        Condition::Prone,
        Condition::Restrained,
        Condition::Stunned,
        Condition::Unconscious,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Condition::Blinded => "blinded",
            Condition::Charmed => "charmed",
            Condition::Deafened => "deafened",
            Condition::Exhaustion => "exhaustion",
            Condition::Frightened => "frightened",
            Condition::Grappled => "grappled",
            Condition::Incapacitated => "incapacitated",
            Condition::Invisible => "invisible",
            Condition::Paralyzed => "paralyzed",
            Condition::Petrified => "petrified",
            Condition::Poisoned => "poisoned",
            Condition::Prone => "prone",
            Condition::Restrained => "restrained",
            Condition::Stunned => "stunned",
            Condition::Unconscious => "unconscious",
        }
    }

    pub fn parse(text: &str) -> Option<Condition> {
        let lower = text.trim().to_ascii_lowercase();
        Condition::ALL.into_iter().find(|c| c.name() == lower)
    }
}

/// A challenge rating as written (`"1/4"`, `"21"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChallengeRating(pub String);

impl ChallengeRating {
    /// The numeric value: `"1/4"` → 0.25. `None` for "Unknown" and the like.
    pub fn value(&self) -> Option<f64> {
        let text = self.0.trim();
        match text.split_once('/') {
            Some((n, d)) => {
                let (n, d): (f64, f64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
                (d != 0.0).then(|| n / d)
            }
            None => text.parse().ok(),
        }
    }

    /// The proficiency bonus for this CR (CR 0–4: +2, 5–8: +3, … 29–30: +9).
    pub fn proficiency_bonus(&self) -> Option<i32> {
        let cr = self.value()?;
        Some(if cr < 5.0 {
            2
        } else {
            // Integer CRs from 5 up: +3 for 5–8, +1 for every 4 CRs after.
            2 + ((cr as i32 - 1) / 4)
        })
    }

    /// Experience points for defeating a creature of this CR.
    pub fn xp(&self) -> Option<i64> {
        let cr = self.value()?;
        let fractional = [(0.125, 25), (0.25, 50), (0.5, 100)];
        if let Some((_, xp)) = fractional.iter().find(|(c, _)| (cr - c).abs() < 1e-9) {
            return Some(*xp);
        }
        const XP: [i64; 31] = [
            10, 200, 450, 700, 1_100, 1_800, 2_300, 2_900, 3_900, 5_000, 5_900, 7_200, 8_400,
            10_000, 11_500, 13_000, 15_000, 18_000, 20_000, 22_000, 25_000, 33_000, 41_000, 50_000,
            62_000, 75_000, 90_000, 105_000, 120_000, 135_000, 155_000,
        ];
        if cr.fract() != 0.0 || cr < 0.0 {
            return None;
        }
        XP.get(cr as usize).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_round_down() {
        let cases = [
            (0, -5),
            (1, -5),
            (8, -1),
            (9, -1),
            (10, 0),
            (11, 0),
            (16, 3),
            (21, 5),
            (30, 10),
        ];
        for (score, modifier) in cases {
            assert_eq!(ability_modifier(score), modifier, "{score}");
        }
    }

    #[test]
    fn ability_scores_stay_within_0_to_30() {
        let mut scores = AbilityScores::default();
        scores.set(Ability::Str, 35);
        scores.set(Ability::Dex, -3);
        assert_eq!(scores.get(Ability::Str), 30);
        assert_eq!(scores.get(Ability::Dex), 0);
        assert_eq!(scores.modifier(Ability::Str), 10);
        assert_eq!(scores.modifier(Ability::Dex), -5);
        // A stored sheet with an out-of-range score reads as the nearest limit.
        let stored = AbilityScores {
            con: 99,
            ..AbilityScores::default()
        };
        assert_eq!(stored.modifier(Ability::Con), 10);
    }

    #[test]
    fn proficiency_bonus_by_level() {
        let cases = [
            (0, 2),
            (1, 2),
            (4, 2),
            (5, 3),
            (8, 3),
            (9, 4),
            (13, 5),
            (16, 5),
            (17, 6),
            (20, 6),
            (21, 7),
            (73, 20),
            (500, 20),
        ];
        for (level, bonus) in cases {
            assert_eq!(proficiency_bonus_for_level(level), bonus, "level {level}");
        }
    }

    #[test]
    fn challenge_ratings() {
        let cr = |s: &str| ChallengeRating(s.to_owned());
        assert_eq!(cr("1/4").value(), Some(0.25));
        assert_eq!(cr("Unknown").value(), None);
        let pb: Vec<i32> = [
            "0", "1/8", "4", "5", "8", "9", "12", "13", "16", "17", "20", "21", "24", "25", "28",
            "29", "30",
        ]
        .iter()
        .filter_map(|c| cr(c).proficiency_bonus())
        .collect();
        assert_eq!(pb, [2, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9]);
        assert_eq!(cr("21").xp(), Some(33_000));
        assert_eq!(cr("1/2").xp(), Some(100));
        assert_eq!(cr("0").xp(), Some(10));
        assert_eq!(cr("30").xp(), Some(155_000));
    }

    #[test]
    fn parsing_codes() {
        assert_eq!(Ability::parse("Dexterity"), Some(Ability::Dex));
        assert_eq!(Ability::parse("con"), Some(Ability::Con));
        assert_eq!(Skill::parse("sleight of hand"), Some(Skill::SleightOfHand));
        assert_eq!(Skill::parse("animal_handling"), Some(Skill::AnimalHandling));
        assert_eq!(DamageType::parse("Force"), Some(DamageType::Force));
        assert_eq!(Condition::parse("Paralyzed"), Some(Condition::Paralyzed));
        assert_eq!(Size::from_code("H").map(Size::squares), Some(3));
        assert_eq!(Proficiency::Half.bonus(3), 1);
    }
}
