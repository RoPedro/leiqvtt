//! The traits a race gives (docs/CLASS_SHEETS.md §6.10), such as Darkvision: the named
//! blocks of its compendium entry. They aren't entries of their own, so each gets a key
//! made from the race's.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::class_features::{FeatureAction, action_of};

/// The kind a trait has among a sheet's features.
pub const RACE_TRAIT: &str = "race_trait";

/// Blocks that describe the race, or that the sheet shows elsewhere.
const NOT_TRAITS: &[&str] = &[
    "age",
    "alignment",
    "appearance",
    "creature type",
    "language",
    "languages",
    "size",
    "speed",
];

/// Traits whose text names an action that isn't the cost of using them: it belongs to
/// one of several options, or to a side effect. Checked against every imported race.
const NO_ACTION: &[&str] = &[
    "animal enhancement",
    "azeroth elven lineage",
    "giant ancestry",
    "gnomish lineage",
    "gnomish lineage (rock gnome)",
    "tauren lineage",
    "tinker",
];

/// How the books open a trait that comes later than level 1. A level further into the
/// text only improves a trait the character already has.
static GAINED_AT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:when you reach|once you reach|starting at|at) (?:character level (\d+)|(\d+)(?:st|nd|rd|th) level)\b",
    )
    .ok()
});

#[derive(Debug, Clone, PartialEq)]
pub struct RaceTrait {
    /// `elf (high)|phb|cantrip`.
    pub key: String,
    pub name: String,
    pub level: i32,
    /// The subrace's own, not its race's.
    pub subrace: bool,
    pub action: Option<FeatureAction>,
    /// Its block of the entry, with the text.
    pub block: Value,
}

fn blocks(data: &Value) -> &[Value] {
    data.get("entries")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn gained_at(block: &Value) -> i32 {
    let first = blocks(block).first().and_then(Value::as_str);
    first
        .and_then(|text| GAINED_AT.as_ref()?.captures(text))
        .and_then(|found| found.get(1).or_else(|| found.get(2))?.as_str().parse().ok())
        .unwrap_or(1)
}

/// The traits a character of this level has, by level and then in the book's order.
/// `key` is the entry whose rules apply: the subrace's, which includes its race's.
pub fn traits(key: &str, race: &Value, subrace: Option<&Value>, level: i32) -> Vec<RaceTrait> {
    let mut out: Vec<RaceTrait> = Vec::new();
    for block in blocks(subrace.unwrap_or(race)) {
        let Some(name) = block.get("name").and_then(Value::as_str) else {
            continue;
        };
        let lower = name.to_lowercase();
        let gained = gained_at(block);
        if NOT_TRAITS.contains(&lower.as_str()) || gained > level {
            continue;
        }
        let key = format!("{key}|{lower}");
        if out.iter().any(|t| t.key == key) {
            continue;
        }
        out.push(RaceTrait {
            key,
            name: name.to_owned(),
            level: gained,
            subrace: subrace.is_some() && !blocks(race).contains(block),
            action: if NO_ACTION.contains(&lower.as_str()) {
                None
            } else {
                action_of("", block)
            },
            block: block.clone(),
        });
    }
    out.sort_by_key(|t| t.level);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn block(name: &str, text: &str) -> Value {
        json!({"type": "entries", "name": name, "entries": [text]})
    }

    fn summary(traits: &[RaceTrait]) -> Vec<(&str, i32, bool)> {
        traits
            .iter()
            .map(|t| (t.name.as_str(), t.level, t.subrace))
            .collect()
    }

    #[test]
    fn named_blocks_are_traits_except_descriptions() {
        let race = json!({"entries": [
            "Some words.",
            block("Age", "They get old."),
            block("Languages", "They talk."),
            block("Night Eyes", "You see in the dark."),
        ]});
        let subrace = json!({"entries": [
            block("Age", "They get old."),
            block("Night Eyes", "You see in the dark."),
            block("Trick", "You know a trick."),
        ]});
        assert_eq!(
            summary(&traits("testling|tst", &race, None, 1)),
            [("Night Eyes", 1, false)]
        );
        let both = traits("testling (odd)|tst", &race, Some(&subrace), 1);
        assert_eq!(
            summary(&both),
            [("Night Eyes", 1, false), ("Trick", 1, true)]
        );
        assert_eq!(both[1].key, "testling (odd)|tst|trick");
        assert_eq!(both[1].block["entries"][0], "You know a trick.");
        assert!(traits("bare|tst", &json!({}), None, 20).is_empty());
    }

    #[test]
    fn a_trait_gained_later_waits_for_its_level() {
        let race = json!({"entries": [
            block("Wings", "When you reach character level 5, you can fly."),
            block("Glow", "Starting at 3rd level, you can glow."),
            block("Spark", "You know a spell. When you reach 3rd level, you know another."),
        ]});
        let at = |level| {
            traits("testling|tst", &race, None, level)
                .iter()
                .map(|t| (t.name.clone(), t.level))
                .collect::<Vec<_>>()
        };
        let named = |list: &[(&str, i32)]| {
            list.iter()
                .map(|(n, l)| ((*n).to_owned(), *l))
                .collect::<Vec<_>>()
        };
        assert_eq!(at(1), named(&[("Spark", 1)]));
        assert_eq!(at(3), named(&[("Spark", 1), ("Glow", 3)]));
        assert_eq!(at(5), named(&[("Spark", 1), ("Glow", 3), ("Wings", 5)]));
    }

    #[test]
    fn traits_name_their_action() {
        let race = json!({"entries": [
            block("Hop", "As a bonus action, you can hop."),
            block("Giant Ancestry", "Choose one. As a bonus action, you can teleport."),
        ]});
        let actions: Vec<_> = traits("testling|tst", &race, None, 1)
            .iter()
            .map(|t| t.action)
            .collect();
        assert_eq!(actions, [Some(FeatureAction::Bonus), None]);
    }
}
