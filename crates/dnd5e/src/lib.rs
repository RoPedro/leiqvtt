//! D&D 5e rules for leiqvtt sheets (docs/TODO.md §6).
//!
//! - [`creature`]: the **definition** layer, a declared stat block (NPCs, and PCs in
//!   manual mode later).
//! - [`derive`]: the **derived** layer, computed from the definition plus hand-set
//!   overrides.
//! - [`rollable`]: roll buttons and limited uses, read from 5etools text tags.
//! - [`fivetools`]: converts compendium monster entries into creatures.
//!
//! Pure: no I/O, clock or RNG (AGENTS.md rule 6). Compiles to `wasm32-unknown-unknown`
//! so the web app can run the same rules.

pub mod core;
pub mod creature;
pub mod derive;
pub mod fivetools;
pub mod rollable;

pub use crate::core::{
    Ability, AbilityScores, ChallengeRating, Condition, DamageType, Proficiency, Size, Skill,
    ability_modifier,
};
pub use creature::Creature;
pub use derive::{Derived, Overrides, Stat, derive};
