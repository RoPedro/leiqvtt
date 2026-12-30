//! D&D 5e rules for leiqvtt sheets (docs/TODO.md §6).
//!
//! - [`creature`]: the **definition** layer, a declared stat block (NPCs, and PCs in
//!   manual mode later).
//! - [`derive`]: the **derived** layer, computed from the definition plus hand-set
//!   overrides.
//! - [`actions`]: a character's attacks and spells: attack bonus, save DC, damage with
//!   critical hits, cantrip and spell slot scaling.
//! - [`checks`]: saving throws, skill checks and the one proficiency check every sheet
//!   uses.
//! - [`class_features`]: the features a class and subclass give at a level.
//! - [`races`]: races with their subraces, and the skills they put on a sheet.
//! - [`race_traits`]: the traits a race gives at a level.
//! - [`backgrounds`]: backgrounds, their features and the skills they put on a sheet.
//! - [`proficiencies`]: what a race, background or class makes a character proficient in.
//! - [`death_saves`]: death saving throws.
//! - [`hit_points`]: a character's maximum hit points and what the sheet's boxes accept.
//! - [`rollable`]: roll buttons and limited uses, read from 5etools text tags.
//! - [`drafts`]: attacks and spells filled in from compendium weapons and spells.
//! - [`fivetools`]: converts compendium monster entries into creatures.
//!
//! Pure: no I/O, clock or RNG (AGENTS.md rule 6). Compiles to `wasm32-unknown-unknown`
//! so the web app can run the same rules.

pub mod actions;
pub mod backgrounds;
pub mod checks;
pub mod class_features;
pub mod core;
pub mod creature;
pub mod death_saves;
pub mod derive;
pub mod drafts;
pub mod fivetools;
pub mod hit_points;
pub mod proficiencies;
pub mod race_traits;
pub mod races;
pub mod rollable;

pub use crate::checks::{ProficiencyTarget, check_bonus, check_proficiency, proficiency_bonus};
pub use crate::core::{
    ABILITY_SCORE_MAX, ABILITY_SCORE_MIN, Ability, AbilityScores, ChallengeRating, Condition,
    DamageType, PROFICIENCY_BONUS_MAX, Proficiency, Size, Skill, ability_modifier,
    proficiency_bonus_for_level,
};
pub use creature::Creature;
pub use derive::{Derived, Overrides, Stat, derive};
