//! A character's class features (docs/CLASS_SHEETS.md §6.2 and §6.6): which entries of a
//! class and subclass are features at a level, and which kind of action each one takes.
//!
//! Input is the class and subclass as stored in the compendium (5etools' format) with the
//! features they list. Only references come out: the text stays in the compendium.

use std::sync::LazyLock;

use leiqvtt_compendium::references;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The class a sheet follows, by compendium key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassChoice {
    /// `barbarian|phb`.
    pub class: String,
    /// `berserker|barbarian|phb|phb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subclass: Option<String>,
}

/// What a feature costs to use on a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureAction {
    /// Set by hand: no label, whatever the text says.
    None,
    Action,
    Bonus,
    Reaction,
}

/// What the player or GM changed about one feature. Fields left out follow the class.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureChoice {
    pub kind: String,
    pub key: String,
    /// `false` hides a class feature; `true` adds an optional one or any other entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<FeatureAction>,
}

/// Most hand-made feature choices one sheet holds.
pub const FEATURE_CHOICES_MAX: usize = 300;

/// A compendium entry a class or subclass is made of.
#[derive(Debug, Clone, Copy)]
pub struct Entry<'a> {
    pub kind: &'a str,
    pub key: &'a str,
    pub name: &'a str,
    pub data: &'a Value,
}

/// One line of the features list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassFeature {
    /// The entry first gained: it identifies the feature on the sheet.
    pub kind: String,
    pub key: String,
    pub name: String,
    pub level: i32,
    pub subclass: bool,
    /// An optional replacement or addition (Tasha's): the player decides.
    pub optional: bool,
    /// Every entry whose text describes it, oldest first: later ones improve it.
    pub parts: Vec<String>,
    pub action: Option<FeatureAction>,
}

/// Whether a class's list only marks where a subclass feature goes ("Primal Path",
/// "Subclass Feature"). The flag alone isn't enough: the 2014 Cleric's Channel Divinity
/// carries it and is a feature of its own.
fn is_placeholder(class: &Value, reference: &Value) -> bool {
    let flagged = reference
        .get("gainSubclassFeature")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let Some(text) = reference.get("classFeature").and_then(Value::as_str) else {
        return false;
    };
    let name = text.split('|').next().unwrap_or("").trim().to_lowercase();
    let title = class
        .get("subclassTitle")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    flagged && (name == title || name.ends_with(" feature") || name.ends_with(" subclass"))
}

fn placeholders(class: &Value) -> Vec<String> {
    class
        .get("classFeatures")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|r| is_placeholder(class, r))
        .filter_map(|r| r.get("classFeature")?.as_str())
        .filter_map(references::class_feature_key)
        .collect()
}

/// The faces of a class's hit die (`hd` in its entry).
pub fn hit_die(class: &Value) -> Option<i32> {
    i32::try_from(class.pointer("/hd/faces")?.as_i64()?).ok()
}

/// The level at which a class picks its subclass.
pub fn subclass_level(class: &Value) -> Option<i32> {
    placeholders(class)
        .iter()
        .filter_map(|key| key_level("class_feature", key))
        .min()
}

/// The subclass's opening entry ("Path of the Berserker"), its description and not a
/// feature. It's always the first one listed.
pub fn subclass_intro(subclass: &Value) -> Option<String> {
    let first = subclass.get("subclassFeatures")?.as_array()?.first()?;
    first
        .as_str()
        .or_else(|| first.get("subclassFeature")?.as_str())
        .and_then(references::subclass_feature_key)
}

/// The level in a feature's key. Not the entry's own level: a feature several classes
/// share is stored once, under one of them.
fn key_level(kind: &str, key: &str) -> Option<i32> {
    let index = if kind == "subclass_feature" { 5 } else { 3 };
    key.split('|').nth(index)?.parse().ok()
}

static SUFFIX: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)\s*(?:\([^()]*\)|\bimprovements?)\s*$").ok());

/// The name without "(two uses)", "(d8)" or "Improvement".
fn base_name(name: &str) -> String {
    let base = match SUFFIX.as_ref() {
        Some(suffix) => suffix.replace(name, ""),
        None => name.into(),
    };
    let base = base.trim();
    if base.is_empty() { name } else { base }.to_lowercase()
}

fn is_improvement(name: &str) -> bool {
    let name = name.to_lowercase();
    name.ends_with(" improvement") || name.ends_with(" improvements")
}

/// Every entry of the class and subclass, whatever the level, that could be a feature.
/// The sheet uses it to tell "not reached yet" from "added by hand".
pub fn belongs(kind: &str, key: &str, class: &[Entry<'_>], subclass: &[Entry<'_>]) -> bool {
    class
        .iter()
        .chain(subclass)
        .any(|e| e.kind == kind && e.key == key)
}

/// The features of `class` (and `subclass`, once chosen) at `level`, by level, the
/// class's before the subclass's. `class_entries` and `subclass_entries` are the entries
/// each is made of, in reading order.
pub fn features(
    class: &Value,
    class_entries: &[Entry<'_>],
    subclass: Option<&Value>,
    subclass_entries: &[Entry<'_>],
    level: i32,
) -> Vec<ClassFeature> {
    let mut skip = placeholders(class);
    skip.extend(subclass.and_then(subclass_intro));

    let mut gained: Vec<(i32, bool, &Entry<'_>)> = class_entries
        .iter()
        .map(|e| (false, e))
        .chain(subclass_entries.iter().map(|e| (true, e)))
        .filter(|(_, e)| matches!(e.kind, "class_feature" | "subclass_feature"))
        .filter(|(_, e)| !skip.iter().any(|key| key == e.key))
        .filter(|(_, e)| !e.name.eq_ignore_ascii_case("Ability Score Improvement"))
        .filter_map(|(sub, e)| Some((key_level(e.kind, e.key)?, sub, e)))
        .filter(|(l, _, _)| *l <= level)
        .collect();
    gained.sort_by_key(|(l, sub, _)| (*l, *sub));

    let mut out: Vec<(String, i32, ClassFeature)> = Vec::new();
    for (l, sub, entry) in gained {
        let base = base_name(entry.name);
        let optional = entry
            .data
            .get("isClassFeatureVariant")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        // The same feature again at a later level only improves it.
        let earlier = out.iter_mut().find(|(name, last, f)| {
            *name == base && *last < l && f.subclass == sub && f.optional == optional
        });
        if let Some((_, last, feature)) = earlier {
            *last = l;
            feature.parts.push(entry.key.to_owned());
            if !is_improvement(entry.name) {
                feature.name = entry.name.to_owned();
            }
            if feature.action.is_none() {
                feature.action = action_of(entry.key, entry.data);
            }
            continue;
        }
        out.push((
            base,
            l,
            ClassFeature {
                kind: entry.kind.to_owned(),
                key: entry.key.to_owned(),
                name: entry.name.to_owned(),
                level: l,
                subclass: sub,
                optional,
                parts: vec![entry.key.to_owned()],
                action: action_of(entry.key, entry.data),
            },
        ));
    }
    out.into_iter().map(|(_, _, feature)| feature).collect()
}

/// Features of the 2014 Player's Handbook whose text names two kinds of action, or one
/// that isn't theirs: name, class, and the right answer.
const CORRECTIONS: &[(&str, &str, Option<FeatureAction>)] = &[
    ("battle magic", "bard", Some(FeatureAction::Bonus)),
    ("war magic", "fighter", Some(FeatureAction::Bonus)),
    ("improved war magic", "fighter", Some(FeatureAction::Bonus)),
    ("wild shape", "druid", Some(FeatureAction::Action)),
    ("combat wild shape", "druid", Some(FeatureAction::Bonus)),
    (
        "channel divinity: invoke duplicity",
        "cleric",
        Some(FeatureAction::Action),
    ),
    ("elder champion", "paladin", Some(FeatureAction::Action)),
    ("arcane charge", "fighter", None),
    ("hide in plain sight", "ranger", None),
    ("wild magic surge", "sorcerer", None),
    ("quivering palm", "monk", None),
];

/// The books' fixed phrases, checked against every 2014 Player's Handbook feature.
static ACTION_PHRASE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:(?P<bonus>bonus action)|(?P<reaction>(?:your|a) reaction)|as an action|(?:use|using) (?:your|an) action|magic action)\b",
    )
    .ok()
});

/// The kind of action a feature takes, or `None` when it needs none (or nobody can
/// tell): a hand-written correction, then the importer's structured value, then the
/// first phrase in the text that names one.
pub fn action_of(key: &str, data: &Value) -> Option<FeatureAction> {
    let mut parts = key.split('|');
    let (name, class) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if key.ends_with("|phb")
        && let Some((_, _, action)) = CORRECTIONS
            .iter()
            .find(|(n, c, _)| *n == name && *c == class)
    {
        return *action;
    }
    match data.get("activationType").and_then(Value::as_str) {
        Some("action") => return Some(FeatureAction::Action),
        Some("bonus") => return Some(FeatureAction::Bonus),
        Some("reaction") => return Some(FeatureAction::Reaction),
        _ => {}
    }
    let mut strings = Vec::new();
    collect_text(data.get("entries")?, &mut strings);
    let phrase = ACTION_PHRASE.as_ref()?;
    strings.iter().find_map(|text| {
        let plain = leiqvtt_compendium::strip_tags(text);
        let found = phrase.captures(&plain)?;
        Some(if found.name("bonus").is_some() {
            FeatureAction::Bonus
        } else if found.name("reaction").is_some() {
            FeatureAction::Reaction
        } else {
            FeatureAction::Action
        })
    })
}

/// The entry's own text: not the names of the features it points at, which have their
/// own lines.
fn collect_text<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| collect_text(v, out)),
        Value::Object(map) => {
            let reference = map
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|t| t.starts_with("ref"));
            if !reference {
                for field in ["entry", "entries", "items", "rows"] {
                    if let Some(v) = map.get(field) {
                        collect_text(v, out);
                    }
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry<'a>(kind: &'a str, key: &'a str, name: &'a str, data: &'a Value) -> Entry<'a> {
        Entry {
            kind,
            key,
            name,
            data,
        }
    }

    #[test]
    fn a_class_and_subclass_become_a_clean_list() {
        let class = json!({"subclassTitle": "Test Path", "classFeatures": [
            "Fury|Tester||1",
            {"classFeature": "Test Path|Tester||3", "gainSubclassFeature": true},
            {"classFeature": "Blessing|Tester||3", "gainSubclassFeature": true},
            {"classFeature": "Path feature|Tester||6", "gainSubclassFeature": true},
        ]});
        let subclass = json!({"subclassFeatures": ["Path of Tests|Tester||Tests||3"]});
        let plain = json!({"entries": ["Nothing to do."]});
        let variant = json!({"entries": [], "isClassFeatureVariant": true});
        let bonus =
            json!({"entries": ["You can do it as a {@action bonus action|x|bonus action}."]});
        let class_entries = [
            entry(
                "class_feature",
                "fury|tester|phb|1|phb",
                "Fury (1 die)",
                &plain,
            ),
            entry(
                "class_feature",
                "test path|tester|phb|3|phb",
                "Test Path",
                &plain,
            ),
            entry(
                "class_feature",
                "blessing|tester|phb|3|phb",
                "Blessing",
                &plain,
            ),
            entry("class_feature", "extra|tester|phb|3|tce", "Extra", &variant),
            entry(
                "class_feature",
                "ability score improvement|tester|phb|4|phb",
                "Ability Score Improvement",
                &plain,
            ),
            entry(
                "class_feature",
                "path feature|tester|phb|6|phb",
                "Path feature",
                &plain,
            ),
            entry(
                "class_feature",
                "blessing improvement|tester|phb|6|phb",
                "Blessing Improvement",
                &bonus,
            ),
            entry(
                "class_feature",
                "fury|tester|phb|9|phb",
                "Fury (2 dice)",
                &plain,
            ),
        ];
        let subclass_entries = [
            entry(
                "subclass_feature",
                "path of tests|tester|phb|tests|phb|3|phb",
                "Path of Tests",
                &plain,
            ),
            entry(
                "subclass_feature",
                "strike|tester|phb|tests|phb|3|phb",
                "Strike",
                &bonus,
            ),
        ];
        let list = |level, with_subclass: bool| {
            features(
                &class,
                &class_entries,
                with_subclass.then_some(&subclass),
                if with_subclass {
                    &subclass_entries
                } else {
                    &[]
                },
                level,
            )
        };
        let names = |list: &[ClassFeature]| -> Vec<(String, i32)> {
            list.iter().map(|f| (f.name.clone(), f.level)).collect()
        };

        assert_eq!(names(&list(1, true)), [("Fury (1 die)".to_owned(), 1)]);
        let nine = list(9, true);
        assert_eq!(
            names(&nine),
            [
                ("Fury (2 dice)".to_owned(), 1),
                ("Blessing".to_owned(), 3),
                ("Extra".to_owned(), 3),
                ("Strike".to_owned(), 3),
            ]
        );
        assert_eq!(
            nine[0].parts,
            ["fury|tester|phb|1|phb", "fury|tester|phb|9|phb"]
        );
        assert_eq!(
            nine[1].action,
            Some(FeatureAction::Bonus),
            "from its improvement"
        );
        assert!(nine[2].optional && !nine[1].optional);
        assert!(nine[3].subclass);
        // Without a subclass its features and the placeholders are missing.
        assert_eq!(list(9, false).len(), 3);
        assert_eq!(subclass_level(&class), Some(3));
        assert_eq!(
            subclass_intro(&subclass).as_deref(),
            Some("path of tests|tester|phb|tests|phb|3|phb")
        );
    }

    #[test]
    fn the_action_type_comes_from_the_best_source() {
        let text = |t: &str| json!({"entries": [{"type": "entries", "entries": [t]}]});
        for (t, expected) in [
            (
                "You can enter it as a bonus action.",
                Some(FeatureAction::Bonus),
            ),
            (
                "You can use your reaction to do it.",
                Some(FeatureAction::Reaction),
            ),
            ("As an action, you glow.", Some(FeatureAction::Action)),
            ("Your walking speed increases.", None),
            ("You take the Attack action.", None),
        ] {
            assert_eq!(action_of("x|tester|phb|1|phb", &text(t)), expected, "{t}");
        }
        // The importer's value wins over the text.
        let mut data = text("You can use an action.");
        data["activationType"] = json!("bonus");
        assert_eq!(
            action_of("x|tester|xphb|1|xphb", &data),
            Some(FeatureAction::Bonus)
        );
        // A correction wins over both, for the 2014 feature only.
        let palm = "quivering palm|monk|phb|open hand|phb|17|phb";
        assert_eq!(action_of(palm, &text("Use an action to end it.")), None);
        let palm = "quivering palm|monk|xphb|open hand|xphb|17|xphb";
        assert_eq!(
            action_of(palm, &text("Use an action to end it.")),
            Some(FeatureAction::Action)
        );
    }
}
