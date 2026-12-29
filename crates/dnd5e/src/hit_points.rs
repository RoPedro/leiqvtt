//! A character's hit points: the maximum from class, level and Constitution, and what the
//! hit points boxes on the sheet accept.
//!
//! The boxes take a new value or a small macro written around the value they show. With 20
//! showing, `20+5` and `+520` (a `+5` typed in front of the 20) both add 5. The sign always
//! comes right before the change, so `5+20` is refused.

use serde::{Deserialize, Serialize};

use crate::core::Ability;
use crate::creature::Creature;

/// Hit points stay within ± this, far past anything in the rules.
pub const HIT_POINTS_LIMIT: i32 = 9_999;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HitPointsError {
    #[error(
        "{text:?} isn't a hit points entry: expected a whole number, or a change such as \
         \"{shown}+5\" or \"-5{shown}\" around the current value"
    )]
    Unreadable { text: String, shown: i32 },
    #[error("{value} hit points is out of range: expected {min} to {HIT_POINTS_LIMIT}")]
    OutOfRange { value: i32, min: i32 },
    #[error("temporary hit points don't add up: expected a new value or a decrease, got {0:?}")]
    TemporaryIncrease(String),
    #[error("there is no maximum to go back to: expected a sheet with a class")]
    NoMaximum,
}

/// What changes during play. The maximum isn't here: it is always computed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitPointState {
    /// `None` while at the maximum, so an unhurt character stays at full hit points when
    /// the maximum changes (a new level, another class). Can be negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<i32>,
    #[serde(default)]
    pub temporary: i32,
}

impl HitPointState {
    pub fn is_default(&self) -> bool {
        *self == HitPointState::default()
    }

    pub fn current(&self, maximum: Option<i32>) -> i32 {
        self.current.or(maximum).unwrap_or(0)
    }

    pub fn adjust(&mut self, change: i32, maximum: Option<i32>) -> Result<(), HitPointsError> {
        self.set(self.current(maximum).saturating_add(change), maximum)
    }

    pub fn reset(&mut self, maximum: Option<i32>) -> Result<(), HitPointsError> {
        maximum.ok_or(HitPointsError::NoMaximum)?;
        self.current = None;
        Ok(())
    }

    /// Applies what was typed in the hit points box while it showed `shown`. A macro
    /// changes the latest value, even if that is no longer the one shown.
    pub fn enter(
        &mut self,
        text: &str,
        shown: i32,
        maximum: Option<i32>,
    ) -> Result<(), HitPointsError> {
        match parse(text, shown)? {
            Entry::Set(value) => self.set(value, maximum),
            Entry::Change(change) => self.adjust(change, maximum),
        }
    }

    /// Same for the temporary hit points box. They never add up (PHB p. 198): a new amount
    /// replaces the old one, and only decreases are changes. They stop at 0.
    pub fn enter_temporary(&mut self, text: &str, shown: i32) -> Result<(), HitPointsError> {
        let value = match parse(text, shown)? {
            Entry::Change(change) if change > 0 => {
                return Err(HitPointsError::TemporaryIncrease(text.to_owned()));
            }
            Entry::Change(change) => self.temporary.saturating_add(change).max(0),
            Entry::Set(value) => value,
        };
        self.temporary = in_range(value, 0)?;
        Ok(())
    }

    fn set(&mut self, value: i32, maximum: Option<i32>) -> Result<(), HitPointsError> {
        let value = in_range(value, -HIT_POINTS_LIMIT)?;
        self.current = (Some(value) != maximum).then_some(value);
        Ok(())
    }
}

fn in_range(value: i32, min: i32) -> Result<i32, HitPointsError> {
    if (min..=HIT_POINTS_LIMIT).contains(&value) {
        Ok(value)
    } else {
        Err(HitPointsError::OutOfRange { value, min })
    }
}

/// The maximum: a stat block's own number, or the one the class gives.
pub fn maximum(creature: &Creature, hit_die: Option<i32>) -> Option<i32> {
    declared_maximum(creature).or_else(|| {
        let constitution = creature.abilities.modifier(Ability::Con);
        Some(class_maximum(
            hit_die?,
            creature.level.unwrap_or(1),
            constitution,
        ))
    })
}

/// The average a stat block gives, or the average of its formula.
pub(crate) fn declared_maximum(creature: &Creature) -> Option<i32> {
    let hit_points = &creature.hit_points;
    hit_points.average.or_else(|| {
        let formula = leiqvtt_model::dice::parse(hit_points.formula.as_deref()?).ok()?;
        i32::try_from(formula.average_floor()?).ok()
    })
}

/// The whole hit die at level 1, then half of it plus 1 at each level, each time with the
/// Constitution modifier. A level always gives at least 1 (PHB p. 15).
fn class_maximum(hit_die: i32, level: i32, constitution: i32) -> i32 {
    let first = (hit_die + constitution).max(1);
    let later = (hit_die / 2 + 1 + constitution).max(1);
    first + later * (level - 1)
}

#[derive(Debug, PartialEq, Eq)]
enum Entry {
    Set(i32),
    Change(i32),
}

fn parse(text: &str, shown: i32) -> Result<Entry, HitPointsError> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let current = shown.to_string();
    // Macros go first: with 5 showing, "-15" is a -1 typed in front of the 5.
    compact
        .strip_prefix(&current)
        .and_then(signed)
        .or_else(|| compact.strip_suffix(&current).and_then(signed))
        .map(Entry::Change)
        .or_else(|| whole_number(&compact).map(Entry::Set))
        .ok_or_else(|| HitPointsError::Unreadable {
            text: text.to_owned(),
            shown,
        })
}

/// A sign followed by digits.
fn signed(text: &str) -> Option<i32> {
    if let Some(amount) = text.strip_prefix('+') {
        digits(amount)
    } else {
        digits(text.strip_prefix('-')?).map(|amount| -amount)
    }
}

/// A value to set. `+5` isn't one: it looks like a change but doesn't say to what.
fn whole_number(text: &str) -> Option<i32> {
    match text.strip_prefix('-') {
        Some(amount) => digits(amount).map(|amount| -amount),
        None => digits(text),
    }
}

fn digits(text: &str) -> Option<i32> {
    // `parse` alone would accept another sign ("+-5").
    if text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entered(text: &str, shown: i32) -> Result<i32, HitPointsError> {
        let mut state = HitPointState {
            current: Some(shown),
            temporary: 0,
        };
        state.enter(text, shown, Some(40))?;
        Ok(state.current(Some(40)))
    }

    #[test]
    fn the_maximum_follows_the_hit_die_level_and_constitution() {
        let mut fighter = Creature::character("Thorin");
        assert_eq!(maximum(&fighter, None), None, "no class yet");
        assert_eq!(maximum(&fighter, Some(10)), Some(10));
        fighter.abilities.set(Ability::Con, 14);
        assert_eq!(maximum(&fighter, Some(10)), Some(12));
        fighter.level = Some(5);
        assert_eq!(maximum(&fighter, Some(10)), Some(12 + 4 * 8));
        // -5 on a d6 would lose hit points; each later level still gives 1.
        fighter.abilities.set(Ability::Con, 0);
        assert_eq!(maximum(&fighter, Some(6)), Some(1 + 4));
        // A stat block's own number wins.
        fighter.hit_points.average = Some(99);
        assert_eq!(maximum(&fighter, Some(10)), Some(99));
    }

    #[test]
    fn a_number_replaces_the_value() {
        assert_eq!(entered("25", 20), Ok(25));
        assert_eq!(entered(" 0 ", 20), Ok(0));
        assert_eq!(entered("-7", 20), Ok(-7));
        assert_eq!(entered("-5", -5), Ok(-5), "Enter with nothing changed");
    }

    #[test]
    fn macros_change_the_value_from_either_side() {
        assert_eq!(entered("20+5", 20), Ok(25));
        assert_eq!(entered("+520", 20), Ok(25));
        assert_eq!(entered("+5 20", 20), Ok(25));
        assert_eq!(entered("20-5", 20), Ok(15));
        assert_eq!(entered("-520", 20), Ok(15));
        assert_eq!(entered("20 - 25", 20), Ok(-5));
        // Around a negative value.
        assert_eq!(entered("-5+3", -5), Ok(-2));
        assert_eq!(entered("+3-5", -5), Ok(-2));
        assert_eq!(entered("-5-3", -5), Ok(-8));
        assert_eq!(entered("-3-5", -5), Ok(-8));
    }

    #[test]
    fn anything_else_is_refused() {
        for text in [
            "5+20", "5-20", "19+5", "20+", "+", "-", "", "+5", "20+5+5", "20+-5", "abc", "20*2",
            "2.5",
        ] {
            assert!(
                matches!(entered(text, 20), Err(HitPointsError::Unreadable { .. })),
                "{text:?}"
            );
        }
        assert!(matches!(
            entered("10000", 20),
            Err(HitPointsError::OutOfRange { value: 10_000, .. })
        ));
        assert!(entered("20+99999999999", 20).is_err());
    }

    #[test]
    fn a_macro_applies_to_the_latest_value() {
        let mut state = HitPointState {
            current: Some(12), // someone else dealt 8 damage meanwhile
            temporary: 0,
        };
        assert_eq!(state.enter("20+5", 20, Some(40)), Ok(()));
        assert_eq!(state.current, Some(17));
    }

    #[test]
    fn full_hit_points_follow_the_maximum() {
        let mut state = HitPointState::default();
        assert_eq!(state.current(Some(12)), 12);
        assert_eq!(state.current(Some(20)), 20, "a level up");
        assert_eq!(state.adjust(-1, Some(20)), Ok(()));
        assert_eq!(state.current(Some(28)), 19, "hurt: stays where it was");
        assert_eq!(state.reset(Some(28)), Ok(()));
        assert_eq!(state.current(Some(28)), 28);
        assert_eq!(state.reset(None), Err(HitPointsError::NoMaximum));
    }

    #[test]
    fn temporary_hit_points_are_replaced_or_lost_never_added() {
        let mut state = HitPointState::default();
        assert_eq!(state.enter_temporary("10", 0), Ok(()));
        assert_eq!(state.enter_temporary("10-3", 10), Ok(()));
        assert_eq!(state.temporary, 7);
        assert_eq!(state.enter_temporary("-27", 7), Ok(()));
        assert_eq!(state.temporary, 5);
        for text in ["5+3", "+35"] {
            assert!(matches!(
                state.enter_temporary(text, 5),
                Err(HitPointsError::TemporaryIncrease(_))
            ));
        }
        assert!(state.enter_temporary("-3", 5).is_err());
        assert_eq!(state.temporary, 5, "refused entries change nothing");
        assert_eq!(state.enter_temporary("5-8", 5), Ok(()));
        assert_eq!(state.temporary, 0);
    }
}
