//! Death saving throws (PHB p. 197): an unmodified d20 at 0 hit points.

use serde::{Deserialize, Serialize};

/// Three successes: stable. Three failures: dead.
pub const DEATH_SAVES_MAX: i32 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeathSaves {
    #[serde(default)]
    pub successes: i32,
    #[serde(default)]
    pub failures: i32,
}

impl DeathSaves {
    pub fn is_default(&self) -> bool {
        *self == DeathSaves::default()
    }

    /// Counts a rolled d20: 10 or more succeeds, a 20 fills the successes and a 1 fails
    /// twice.
    pub fn record(&mut self, die: u32) {
        let (successes, failures) = match die {
            20.. => (DEATH_SAVES_MAX, 0),
            10..=19 => (1, 0),
            2..=9 => (0, 1),
            _ => (0, 2),
        };
        self.successes = (self.successes + successes).min(DEATH_SAVES_MAX);
        self.failures = (self.failures + failures).min(DEATH_SAVES_MAX);
    }

    /// Regaining hit points clears both counts. Hit points here go below 0, so it takes
    /// getting back above it.
    pub fn after_hit_points(&mut self, before: i32, after: i32) {
        if after > before && after > 0 {
            *self = DeathSaves::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saves(successes: i32, failures: i32) -> DeathSaves {
        DeathSaves {
            successes,
            failures,
        }
    }

    #[test]
    fn a_d20_counts_as_successes_or_failures() {
        for (die, expected) in [
            (1, saves(0, 2)),
            (2, saves(0, 1)),
            (9, saves(0, 1)),
            (10, saves(1, 0)),
            (19, saves(1, 0)),
            (20, saves(3, 0)),
        ] {
            let mut counted = DeathSaves::default();
            counted.record(die);
            assert_eq!(counted, expected, "{die}");
        }
    }

    #[test]
    fn counts_add_up_to_three() {
        let mut counted = saves(1, 2);
        counted.record(1);
        assert_eq!(counted, saves(1, 3));
        counted.record(20);
        assert_eq!(counted, saves(3, 3));
        counted.record(15);
        assert_eq!(counted, saves(3, 3));
    }

    #[test]
    fn regaining_hit_points_clears_them() {
        for (before, after, cleared) in [
            (0, 1, true),
            (-5, 3, true),
            (-5, -2, false),
            (0, -4, false),
            (5, 4, false),
        ] {
            let mut counted = saves(1, 2);
            counted.after_hit_points(before, after);
            assert_eq!(counted.is_default(), cleared, "{before} to {after}");
        }
    }
}
