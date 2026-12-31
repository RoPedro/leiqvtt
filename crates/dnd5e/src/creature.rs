//! A creature's **definition**: the declared stat block (docs/TODO.md §6, layer 1).
//!
//! NPC sheets store this, copied from a compendium entry and editable by the GM. Numbers
//! here are taken as given; [`crate::derive`] fills in what is missing (modifiers, saves
//! and skills not listed, passive Perception, spell DCs…).
//!
//! Text keeps 5etools inline tags (`{@spell Fireball|XPHB}`) for the client to render;
//! anything the UI acts on is extracted into structured fields ([`Rollable`], [`Uses`]).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::actions::Action;
use crate::core::{
    Ability, AbilityScores, ChallengeRating, Condition, DamageType, Proficiency, Size, Skill,
};
use crate::death_saves::DeathSaves;
use crate::hit_points::HitPointState;
use crate::rollable::{Rollable, Uses};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Creature {
    pub name: String,
    /// Where it came from, for "update from compendium" and citations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// Usually one; some creatures can be either of two sizes.
    pub size: Vec<Size>,
    pub creature_type: CreatureType,
    /// 5etools alignment codes: `L`, `N`, `C`, `G`, `E`, `U` (unaligned), `A` (any),
    /// `NX`/`NY` (neutral on one axis). Clients translate them.
    #[serde(default)]
    pub alignment: Vec<String>,
    /// Free text when the alignment is unusual ("chaotic evil when possessed").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment_note: Option<String>,
    #[serde(default)]
    pub armor_class: Vec<ArmorClass>,
    pub hit_points: HitPoints,
    /// Current and temporary hit points.
    #[serde(default, skip_serializing_if = "HitPointState::is_default")]
    pub hit_point_state: HitPointState,
    #[serde(default, skip_serializing_if = "DeathSaves::is_default")]
    pub death_saves: DeathSaves,
    pub speed: Speed,
    pub initiative: Initiative,
    pub abilities: AbilityScores,
    /// Declared saving throw bonuses (only the listed ones; others use the modifier).
    #[serde(default)]
    pub saves: BTreeMap<Ability, Declared>,
    /// Declared skill bonuses (only the listed ones).
    #[serde(default)]
    pub skills: BTreeMap<Skill, Declared>,
    /// Skill text that isn't one bonus per skill ("one of Arcana, History… +7").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_notes: Vec<String>,
    #[serde(default)]
    pub senses: Vec<Sense>,
    /// Declared passive Perception; derived from Perception when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passive_perception: Option<i32>,
    #[serde(default)]
    pub resistances: Vec<DamageDefense>,
    #[serde(default)]
    pub immunities: Vec<DamageDefense>,
    #[serde(default)]
    pub vulnerabilities: Vec<DamageDefense>,
    #[serde(default)]
    pub condition_immunities: Vec<ConditionDefense>,
    /// Language names as written ("Common", "all", "telepathy 120 ft.").
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub gear: Vec<Gear>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<Challenge>,
    /// Declared proficiency bonus; otherwise it comes from the level (PCs) or the CR.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proficiency_bonus: Option<i32>,
    /// Character level (PCs). The proficiency bonus follows it unless declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<i32>,
    /// Saving throw proficiencies chosen on a sheet (PCs). A declared save bonus (NPC
    /// stat blocks) is used as given instead.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub save_proficiencies: BTreeMap<Ability, Proficiency>,
    /// Skill proficiencies chosen on a sheet (PCs), including expertise.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skill_proficiencies: BTreeMap<Skill, Proficiency>,
    /// Traits, actions, bonus actions, reactions, legendary and mythic actions, in order.
    #[serde(default)]
    pub features: Vec<Feature>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legendary: Option<LegendaryActions>,
    /// The paragraph explaining mythic actions, when the creature has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mythic_header: Option<Value>,
    #[serde(default)]
    pub spellcasting: Vec<Spellcasting>,
    /// The ability spells on the sheet use (PCs): spell save DC and attack bonus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spellcasting_ability: Option<Ability>,
    /// Attacks and spells on the sheet (PCs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// Roll damage right after a hit instead of offering a button in the chat.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_damage: bool,
    /// The class and subclass whose features the sheet lists (PCs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<crate::class_features::ClassChoice>,
    /// Class features hidden, added or relabelled by hand (PCs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feature_choices: Vec<crate::class_features::FeatureChoice>,
    /// The race and subrace, and what they gave (PCs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<crate::races::RaceChoice>,
    /// The background, and what it gave (PCs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<crate::backgrounds::BackgroundChoice>,
}

impl Creature {
    /// A new player character: level 1, every score 10, no proficiencies. The sheet
    /// fills the rest in.
    pub fn character(name: &str) -> Creature {
        Creature {
            name: name.to_owned(),
            origin: None,
            size: vec![Size::Medium],
            creature_type: CreatureType {
                kinds: vec!["humanoid".to_owned()],
                tags: Vec::new(),
                swarm_of: None,
            },
            alignment: Vec::new(),
            alignment_note: None,
            armor_class: Vec::new(),
            hit_points: HitPoints::default(),
            hit_point_state: HitPointState::default(),
            death_saves: DeathSaves::default(),
            speed: Speed::default(),
            initiative: Initiative::default(),
            abilities: AbilityScores::default(),
            saves: BTreeMap::new(),
            skills: BTreeMap::new(),
            skill_notes: Vec::new(),
            senses: Vec::new(),
            passive_perception: None,
            resistances: Vec::new(),
            immunities: Vec::new(),
            vulnerabilities: Vec::new(),
            condition_immunities: Vec::new(),
            languages: Vec::new(),
            gear: Vec::new(),
            challenge: None,
            proficiency_bonus: None,
            level: Some(1),
            save_proficiencies: BTreeMap::new(),
            skill_proficiencies: BTreeMap::new(),
            features: Vec::new(),
            legendary: None,
            mythic_header: None,
            spellcasting: Vec::new(),
            spellcasting_ability: None,
            actions: Vec::new(),
            auto_damage: false,
            class: None,
            feature_choices: Vec::new(),
            race: None,
            background: None,
        }
    }
}

/// A piece of equipment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gear {
    /// Compendium item reference (`component pouch|xphb`) or plain text.
    pub item: String,
    #[serde(default = "one")]
    pub quantity: i32,
    /// Name to show instead of the item's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

fn one() -> i32 {
    1
}

/// The compendium entry a creature was copied from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// Stable compendium key, e.g. `lich|xmm`.
    pub key: String,
    /// Source code, e.g. `XMM`.
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureType {
    /// `undead`, `humanoid`, `dragon`… (or several, joined by the client).
    pub kinds: Vec<String>,
    /// Descriptive tags: `wizard`, `elf`.
    #[serde(default)]
    pub tags: Vec<String>,
    /// A swarm of creatures of this size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swarm_of: Option<Size>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmorClass {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i32>,
    /// What gives it ("natural armor", `{@item plate armor|phb}`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    /// When this AC applies ("with mage armor").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// Text instead of a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HitPoints {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub average: Option<i32>,
    /// Dice formula, e.g. `42d8 + 126`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    /// Text instead of numbers ("equal to the summoner's level").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Speed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walk: Option<SpeedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fly: Option<SpeedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swim: Option<SpeedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub climb: Option<SpeedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burrow: Option<SpeedValue>,
    #[serde(default)]
    pub can_hover: bool,
    /// Extra speed text ("alternate forms", choices).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// A distance in the campaign's unit (feet for 5etools data; never converted).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedValue {
    pub distance: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Initiative {
    /// Times the proficiency bonus added to Dexterity (2024 stat blocks: 1 or 2).
    #[serde(default)]
    pub proficiency: i32,
    /// A declared bonus replacing the calculation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus: Option<i32>,
    #[serde(default)]
    pub advantage: bool,
}

/// A declared bonus as written. `bonus` is `None` when the text isn't a plain number
/// ("+2 plus PB", for summons that use their caster's proficiency bonus).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Declared {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus: Option<i32>,
    /// The rest of the text, e.g. "(+6 while in snake form)".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SenseKind {
    Blindsight,
    Darkvision,
    Tremorsense,
    Truesight,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sense {
    pub kind: SenseKind,
    /// Range in the campaign's unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<i32>,
    /// The full text, e.g. "blindsight 30 ft. (blind beyond this radius)".
    pub text: String,
}

/// A resistance, immunity or vulnerability entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageDefense {
    #[serde(default)]
    pub types: Vec<DamageType>,
    /// Text before the list ("Damage from spells;").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_note: Option<String>,
    /// Qualifier after the list ("from nonmagical attacks").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// True when it only applies under the note's condition.
    #[serde(default)]
    pub conditional: bool,
    /// Text that isn't a damage type list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDefense {
    #[serde(default)]
    pub conditions: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default)]
    pub conditional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Challenge {
    pub rating: ChallengeRating,
    /// Declared XP when it differs from the CR table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp: Option<i64>,
    /// XP when fought in its lair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_lair: Option<i64>,
    /// CR when fought in its lair (2014 style).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lair_rating: Option<ChallengeRating>,
    /// CR as part of a coven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coven_rating: Option<ChallengeRating>,
}

/// Where a feature appears on the sheet, and when it is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Trait,
    Action,
    BonusAction,
    Reaction,
    Legendary,
    Mythic,
}

/// A trait or action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    pub section: Section,
    /// The name with its usage note, as printed ("Legendary Resistance (3/Day)").
    pub name: String,
    /// 5etools entries (text with tags, lists, tables) for display.
    pub entries: Value,
    /// Roll buttons found in the text, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rollables: Vec<Rollable>,
    /// Limited uses, from the name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<Uses>,
    /// Legendary actions that cost more than one use ("Costs 2 Actions").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LegendaryActions {
    /// Uses per round (3 unless stated).
    pub uses: i32,
    /// Uses per round in its lair, when different.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses_lair: Option<i32>,
    /// A custom explanation paragraph, when the creature has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<Value>,
}

/// One spellcasting block ("Spellcasting", "Innate Spellcasting", "Protective Magic").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spellcasting {
    pub name: String,
    /// Where it is shown: as a trait, an action, a bonus action, a reaction or a
    /// legendary action.
    pub section: Section,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability: Option<Ability>,
    /// Declared spell save DC (from the text); derived when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dc: Option<i32>,
    /// Declared spell attack bonus (from the text); derived when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_bonus: Option<i32>,
    /// Text before the spell list.
    #[serde(default)]
    pub header: Value,
    /// Text after the spell list.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub footer: Value,
    pub groups: Vec<SpellGroup>,
    /// True when the block is described in its text and the list shouldn't be shown
    /// separately (5etools `hidden`).
    #[serde(default)]
    pub list_hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellGroup {
    pub frequency: SpellFrequency,
    pub spells: Vec<SpellRef>,
}

/// How often the spells in a group can be cast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SpellFrequency {
    AtWill,
    /// `times` per day; `each` means per spell rather than shared.
    Daily {
        times: i32,
        each: bool,
    },
    /// Per short or long rest (`long` = long rest only).
    Rest {
        times: i32,
        each: bool,
        long: bool,
    },
    /// Recharges on a d6 roll of `min` or higher.
    Recharge {
        min: i32,
    },
    /// Cast as a legendary action costing `cost` uses.
    Legendary {
        cost: i32,
    },
    /// Spells of `level` (0 = cantrips), with spell slots when the block uses them.
    Level {
        level: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slots: Option<i32>,
    },
    /// Anything else, described by `text`.
    Other {
        text: String,
    },
}

/// A spell in a list: `{@spell Fireball|XPHB}` plus any note ("(level 5 version)").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellRef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
