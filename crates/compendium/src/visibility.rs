//! Which compendium content a game shows (docs/TODO.md §1, "Compendium visibility").
//!
//! leiqvtt focuses on plain D&D 5e: by default a game shows the content of its own rules
//! edition, and hides playtest material (Unearthed Arcana) and content from other
//! franchises ("Universes Beyond", such as World of Warcraft). The GM can show each of
//! those. The lists follow 5etools' own `SourceUtil` (MIT, 5etools contributors).

use serde_json::Value;

/// The date the 2024 Player's Handbook was published: sources from this day on are
/// written for the 2024 rules.
const EDITION_2024_SINCE: &str = "2024-09-17";

/// 2014 books that the 2024 books replaced. A 2024 game hides them.
const LEGACY_2014: &[&str] = &["PHB", "DMG", "MM", "Screen", "EEPC", "VGM", "MTF"];

/// Content from other franchises, published for 5e.
const UNIVERSES_BEYOND: &[&str] = &["WoW", "ICC", "XScreenWoW"];

/// What kind of publication a source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceCategory {
    /// Published D&D content (and homebrew the GM imported).
    Standard,
    /// Unearthed Arcana playtest material.
    Playtest,
    /// Another franchise's content for 5e (World of Warcraft).
    UniversesBeyond,
}

pub fn source_category(id: &str) -> SourceCategory {
    if id.starts_with("UA") || id.starts_with("XUA") {
        SourceCategory::Playtest
    } else if UNIVERSES_BEYOND.iter().any(|s| s.eq_ignore_ascii_case(id)) {
        SourceCategory::UniversesBeyond
    } else {
        SourceCategory::Standard
    }
}

/// A rules edition, as content is written for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Dnd2014,
    Dnd2024,
}

impl Edition {
    pub fn other(self) -> Edition {
        match self {
            Edition::Dnd2014 => Edition::Dnd2024,
            Edition::Dnd2024 => Edition::Dnd2014,
        }
    }
}

/// The edition a whole source belongs to, when it belongs to just one: the replaced 2014
/// core books, and anything published since the 2024 Player's Handbook. Everything else
/// (Xanathar's, Tasha's, adventures, undated homebrew) works with both.
pub fn source_edition(id: &str, published: Option<&str>) -> Option<Edition> {
    if LEGACY_2014.iter().any(|s| s.eq_ignore_ascii_case(id)) {
        Some(Edition::Dnd2014)
    } else if published.is_some_and(|date| !date.is_empty() && date >= EDITION_2024_SINCE) {
        Some(Edition::Dnd2024)
    } else {
        None
    }
}

/// The edition an entry says it's for (`"edition": "classic"` or `"one"`), which wins
/// over its source's.
pub fn entry_edition(data: &Value) -> Option<Edition> {
    match data.get("edition").and_then(Value::as_str) {
        Some("classic") => Some(Edition::Dnd2014),
        Some("one") => Some(Edition::Dnd2024),
        _ => None,
    }
}

/// What one viewer sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter {
    /// Only content usable with this edition; `None` shows every edition.
    pub edition: Option<Edition>,
    pub show_playtest: bool,
    pub show_universes_beyond: bool,
}

impl Filter {
    /// Whether the source is shown at all, whatever its entries say about editions.
    pub fn shows_source_category(&self, id: &str) -> bool {
        match source_category(id) {
            SourceCategory::Standard => true,
            SourceCategory::Playtest => self.show_playtest,
            SourceCategory::UniversesBeyond => self.show_universes_beyond,
        }
    }

    /// Whether an entry with no edition of its own is shown, judged by its source.
    /// Playtest and other-franchise content the GM switched on shows in any edition:
    /// turning it on is asking for it.
    pub fn shows_source_edition(&self, id: &str, published: Option<&str>) -> bool {
        if source_category(id) != SourceCategory::Standard {
            return true;
        }
        match (self.edition, source_edition(id, published)) {
            (Some(wanted), Some(edition)) => wanted == edition,
            _ => true,
        }
    }

    /// The full rule for one entry.
    pub fn shows(&self, source_id: &str, published: Option<&str>, data: &Value) -> bool {
        if !self.shows_source_category(source_id) {
            return false;
        }
        if source_category(source_id) != SourceCategory::Standard {
            return true;
        }
        match (self.edition, entry_edition(data)) {
            (None, _) => true,
            (Some(wanted), Some(edition)) => wanted == edition,
            (Some(_), None) => self.shows_source_edition(source_id, published),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PLAIN_2014: Filter = Filter {
        edition: Some(Edition::Dnd2014),
        show_playtest: false,
        show_universes_beyond: false,
    };

    #[test]
    fn sorts_sources() {
        assert_eq!(
            source_category("UATheMysticClass"),
            SourceCategory::Playtest
        );
        assert_eq!(
            source_category("XUA2024PlayerPack"),
            SourceCategory::Playtest
        );
        assert_eq!(source_category("WoW"), SourceCategory::UniversesBeyond);
        assert_eq!(source_category("XGE"), SourceCategory::Standard);
        assert_eq!(
            source_edition("PHB", Some("2014-08-19")),
            Some(Edition::Dnd2014)
        );
        assert_eq!(
            source_edition("XPHB", Some("2024-09-17")),
            Some(Edition::Dnd2024)
        );
        assert_eq!(source_edition("XGE", Some("2017-11-21")), None);
        assert_eq!(source_edition("HB", None), None);
    }

    #[test]
    fn a_2014_game_hides_2024_books_and_the_reverse() {
        let plain = json!({});
        assert!(PLAIN_2014.shows("PHB", Some("2014-08-19"), &plain));
        assert!(PLAIN_2014.shows("XGE", Some("2017-11-21"), &plain));
        assert!(!PLAIN_2014.shows("XPHB", Some("2024-09-17"), &plain));
        let plain_2024 = Filter {
            edition: Some(Edition::Dnd2024),
            ..PLAIN_2014
        };
        assert!(!plain_2024.shows("PHB", Some("2014-08-19"), &plain));
        assert!(plain_2024.shows("XGE", Some("2017-11-21"), &plain));
        assert!(plain_2024.shows("XPHB", Some("2024-09-17"), &plain));
    }

    #[test]
    fn an_entry_edition_wins_over_its_source() {
        let classic = json!({"edition": "classic"});
        let one = json!({"edition": "one"});
        assert!(PLAIN_2014.shows("XGE", None, &classic));
        assert!(!PLAIN_2014.shows("XGE", None, &one));
        assert!(PLAIN_2014.shows("XPHB", Some("2024-09-17"), &classic));
    }

    #[test]
    fn all_editions_and_the_gm_switches() {
        let all = Filter {
            edition: None,
            ..PLAIN_2014
        };
        assert!(all.shows("XPHB", Some("2024-09-17"), &json!({})));
        assert!(!all.shows("UATheMysticClass", None, &json!({})));
        assert!(!all.shows("WoW", Some("2025-01-01"), &json!({})));
        let everything = Filter {
            edition: None,
            show_playtest: true,
            show_universes_beyond: true,
        };
        assert!(everything.shows("UATheMysticClass", None, &json!({})));
        assert!(everything.shows("WoW", Some("2025-01-01"), &json!({})));
        let wow_in_2014 = Filter {
            show_universes_beyond: true,
            ..PLAIN_2014
        };
        assert!(
            wow_in_2014.shows("WoW", Some("2025-01-01"), &json!({})),
            "switched on, it shows in any edition"
        );
    }
}
