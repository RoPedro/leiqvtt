//! Class features that repeat word for word. 5etools stores a feature once per class and
//! level, so the PHB has 63 "Ability Score Improvement" features: the level 4 one is the
//! same text for every class, and so is the level 8 one. The compendium keeps one shared
//! entry per such group (the level 4 ASI, the level 6 ASI only the Fighter gains, …),
//! listing every class that gains it there (`Details::ClassRefs`), and remembers the
//! members' original keys as aliases, so everything that names a feature by class and
//! level (class data, `refClassFeature`, sheets later) still finds it.
//!
//! Members must be the same rule at the same level, from books of the same rules edition:
//! Tasha's Artificer shares the PHB's ASIs, Eberron's 2024 Artificer the XPHB's, but the
//! PHB and XPHB ASIs (different rules) stay apart.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::{Details, Entry, EntryKind};

/// Fields that only say which class and level a member belongs to.
const CLASS_FIELDS: &[&str] = &[
    "className",
    "classSource",
    "subclassShortName",
    "subclassSource",
    "level",
    "page",
];

/// Flags saying which free rules a member is in; they don't change the rule itself.
/// Which free rules a member is in, and other books it also appeared in: notes about the
/// rule, not part of it.
const AVAILABILITY_FIELDS: &[&str] = &[
    "srd",
    "srd52",
    "basicRules",
    "basicRules2024",
    "otherSources",
];

/// The 2024 books repeat the class's own schedule in its first copy of a feature ("You
/// gain this feature again at Barbarian levels 8, 12, and 16."): who gains it when is
/// listed by the shared entry, so that sentence isn't part of the rule.
fn schedule_sentence(class_name: &str) -> Option<Regex> {
    Regex::new(&format!(
        r#" ?You gain this feature again at {} levels [^."]*\."#,
        regex::escape(class_name)
    ))
    .ok()
}

/// A line that only labels the feature for one class: "{@i 4th-level artificer feature}".
static CLASS_LABEL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^\{@i [^{}]*\bfeature\}$").ok());

/// A link to a 5etools page, which some books add and others don't: `{@5etools feat|…}`.
static SITE_LINK: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\{@5etools ([^|}]*)[^}]*\}").ok());

/// `data` with what only belongs to one class taken out of its text: its schedule
/// sentence and its label line.
fn without_class_text(data: &Value, class_name: Option<&str>) -> Value {
    let schedule = class_name.and_then(schedule_sentence);
    fn walk(value: &Value, schedule: Option<&Regex>) -> Value {
        match value {
            Value::String(text) => Value::String(match schedule {
                Some(pattern) => pattern.replace_all(text, "").into_owned(),
                None => text.clone(),
            }),
            Value::Array(items) => Value::Array(
                items
                    .iter()
                    .filter(|item| {
                        !(item.as_str().is_some_and(|text| {
                            CLASS_LABEL.as_ref().is_some_and(|p| p.is_match(text))
                        }))
                    })
                    .map(|item| walk(item, schedule))
                    .collect(),
            ),
            Value::Object(object) => Value::Object(
                object
                    .iter()
                    .map(|(key, item)| (key.clone(), walk(item, schedule)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    walk(data, schedule.as_ref())
}

fn class_name(entry: &Entry) -> Option<&str> {
    entry.data.get("className").and_then(Value::as_str)
}

/// The rule itself: equal for members that are the same feature for different classes.
fn shape(entry: &Entry) -> String {
    let mut data = without_class_text(&entry.data, class_name(entry));
    if let Some(object) = data.as_object_mut() {
        for field in CLASS_FIELDS.iter().chain(AVAILABILITY_FIELDS) {
            object.remove(*field);
        }
        object.remove("source");
    }
    let text = data.to_string();
    match SITE_LINK.as_ref() {
        Some(pattern) => pattern.replace_all(&text, "$1").into_owned(),
        None => text,
    }
}

fn level_of(entry: &Entry) -> Option<i64> {
    entry.data.get("level").and_then(Value::as_i64)
}

/// Merges groups of repeated class and subclass features into shared entries, in place.
/// `is_2024` says whether an entry belongs to the 2024 rules; groups never mix editions.
pub(crate) fn merge_repeated_features(entries: &mut Vec<Entry>, is_2024: impl Fn(&Entry) -> bool) {
    type GroupKey = (EntryKind, String, Option<i64>, bool, String);
    let mut groups: HashMap<GroupKey, Vec<usize>> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if matches!(
            entry.kind,
            EntryKind::ClassFeature | EntryKind::SubclassFeature
        ) {
            groups
                .entry((
                    entry.kind,
                    entry.name.to_lowercase(),
                    level_of(entry),
                    is_2024(entry),
                    shape(entry),
                ))
                .or_default()
                .push(index);
        }
    }
    let mut groups: Vec<Vec<usize>> = groups.into_values().filter(|g| g.len() > 1).collect();
    if groups.is_empty() {
        return;
    }
    // The shared entry is the member from the book most members come from (the PHB over
    // Tasha's); ties and order are settled by key, so keys and content hashes don't change
    // between imports.
    for group in &mut groups {
        let mut per_source: HashMap<String, usize> = HashMap::new();
        for &i in group.iter() {
            *per_source
                .entry(entries[i].source.to_lowercase())
                .or_default() += 1;
        }
        group.sort_by(|&a, &b| {
            let count = |i: usize| per_source[&entries[i].source.to_lowercase()];
            count(b)
                .cmp(&count(a))
                .then_with(|| {
                    entries[a]
                        .source
                        .to_lowercase()
                        .cmp(&entries[b].source.to_lowercase())
                })
                .then_with(|| entries[a].key.cmp(&entries[b].key))
        });
    }
    groups.sort_by_key(|g| g[0]);

    let shared_key = |entry: &Entry| {
        let level = level_of(entry).map(|l| l.to_string()).unwrap_or_default();
        format!(
            "{}|{}|{}",
            entry.name.trim().to_lowercase(),
            level,
            entry.source.trim().to_lowercase()
        )
    };
    // `name|level|source` when it names one group; else the first member keeps its key.
    let mut per_key: HashMap<(EntryKind, String), usize> = HashMap::new();
    for group in &groups {
        let first = &entries[group[0]];
        *per_key.entry((first.kind, shared_key(first))).or_default() += 1;
    }

    let mut drop: HashSet<usize> = HashSet::new();
    for group in groups {
        let first = group[0];
        let short = shared_key(&entries[first]);
        let key = if per_key[&(entries[first].kind, short.clone())] == 1 {
            short
        } else {
            entries[first].key.clone()
        };
        let mut aliases = Vec::new();
        let mut refs = Vec::new();
        for &member in &group {
            let entry = &entries[member];
            if entry.key != key {
                aliases.push(entry.key.clone());
            }
            aliases.extend(entry.aliases.iter().cloned());
            if let Details::ClassRefs(r) = &entry.details {
                refs.extend(r.iter().cloned());
            }
            if member != first {
                drop.insert(member);
            }
        }
        aliases.sort();
        let shared = &mut entries[first];
        let mut data = without_class_text(&shared.data, class_name(shared));
        if let Some(object) = data.as_object_mut() {
            // Members share their level, which stays: lists show it.
            for field in CLASS_FIELDS
                .iter()
                .filter(|f| !matches!(**f, "page" | "level"))
            {
                object.remove(*field);
            }
        }
        shared.data = data;
        shared.key = key;
        shared.aliases = aliases;
        shared.details = Details::ClassRefs(refs);
    }
    let mut index = 0;
    entries.retain(|_| {
        let keep = !drop.contains(&index);
        index += 1;
        keep
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClassRef;
    use serde_json::json;

    fn ordinal(n: i64) -> String {
        let suffix = match (n % 10, n % 100) {
            (_, 11..=13) => "th",
            (1, _) => "st",
            (2, _) => "nd",
            (3, _) => "rd",
            _ => "th",
        };
        format!("{n}{suffix}")
    }

    fn feature(class: &str, source: &str, level: i64, entries: Value) -> Entry {
        let data = json!({"name": "Ability Score Improvement", "source": source, "className": class,
            "classSource": source, "level": level, "page": 50 + level, "entries": entries});
        Entry {
            kind: EntryKind::ClassFeature,
            key: format!(
                "ability score improvement|{}|{}|{level}|{}",
                class.to_lowercase(),
                source.to_lowercase(),
                source.to_lowercase()
            ),
            name: "Ability Score Improvement".into(),
            source: source.into(),
            page: Some(50 + level),
            original: None,
            search_text: String::new(),
            details: Details::ClassRefs(vec![ClassRef {
                class_name: class.into(),
                class_source: source.into(),
                subclass_short_name: None,
                subclass_source: None,
                level: Some(level),
            }]),
            aliases: Vec::new(),
            data,
        }
    }

    fn asi(class: &str, level: i64) -> Entry {
        feature(
            class,
            "PHB",
            level,
            json!([format!(
                "When you reach {} level, you can increase one ability score.",
                ordinal(level)
            )]),
        )
    }

    fn not_2024(_: &Entry) -> bool {
        false
    }

    fn keys(entries: &[Entry]) -> Vec<&str> {
        let mut keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        keys.sort_unstable();
        keys
    }

    #[test]
    fn one_shared_entry_per_level_each_with_its_own_text() {
        let mut entries = vec![
            asi("Fighter", 6),
            asi("Bard", 4),
            asi("Fighter", 4),
            asi("Bard", 8),
            asi("Fighter", 8),
        ];
        merge_repeated_features(&mut entries, not_2024);
        // Level 6 is the Fighter's alone, so it stays as it was.
        assert_eq!(
            keys(&entries),
            [
                "ability score improvement|4|phb",
                "ability score improvement|8|phb",
                "ability score improvement|fighter|phb|6|phb"
            ]
        );
        let level_8 = entries
            .iter()
            .find(|e| e.key == "ability score improvement|8|phb")
            .unwrap();
        assert_eq!(
            level_8.data["entries"][0],
            json!("When you reach 8th level, you can increase one ability score.")
        );
        assert!(level_8.data.get("className").is_none());
        assert_eq!(level_8.data["level"], 8);
        assert_eq!(
            level_8.aliases,
            [
                "ability score improvement|bard|phb|8|phb",
                "ability score improvement|fighter|phb|8|phb"
            ]
        );
        let Details::ClassRefs(refs) = &level_8.details else {
            panic!("no class refs");
        };
        assert_eq!(refs.len(), 2);
    }

    #[test]
    fn another_books_class_with_the_same_rule_shares_the_core_entry() {
        let text = "When you reach 4th level, you can increase one ability score.";
        let mut artificer = feature(
            "Artificer",
            "TCE",
            4,
            json!(["{@i 4th-level artificer feature}", text]),
        );
        if let Some(o) = artificer.data.as_object_mut() {
            o.insert(
                "otherSources".into(),
                json!([{"source": "ERLW", "page": 54}]),
            );
        }
        let mut entries = vec![asi("Bard", 4), asi("Wizard", 4), artificer];
        merge_repeated_features(&mut entries, not_2024);
        assert_eq!(keys(&entries), ["ability score improvement|4|phb"]);
        assert_eq!(entries[0].source, "PHB");
        assert_eq!(entries[0].data["entries"], json!([text]));
        assert!(
            entries[0]
                .aliases
                .contains(&"ability score improvement|artificer|tce|4|tce".to_owned())
        );
    }

    #[test]
    fn the_2024_schedule_sentence_and_site_links_dont_split_a_group() {
        let mut entries = vec![
            feature(
                "Barbarian",
                "XPHB",
                4,
                json!([
                    "Gain a {@5etools feat|feats.html}. You gain this feature again at Barbarian levels 8, 12, and 16."
                ]),
            ),
            feature(
                "Fighter",
                "XPHB",
                4,
                json!([
                    "Gain a {@5etools feat|feats.html}. You gain this feature again at Fighter levels 6, 8, 12, 14, and 16."
                ]),
            ),
            feature(
                "Artificer",
                "EFA",
                4,
                json!([
                    "Gain a feat. You gain this feature again at Artificer levels 8, 12, and 16."
                ]),
            ),
        ];
        merge_repeated_features(&mut entries, |_| true);
        assert_eq!(keys(&entries), ["ability score improvement|4|xphb"]);
        // No class's schedule in the shared text.
        assert_eq!(
            entries[0].data["entries"],
            json!(["Gain a {@5etools feat|feats.html}."])
        );
    }

    #[test]
    fn editions_stay_apart() {
        let mut entries = vec![asi("Bard", 4), asi("Wizard", 4)];
        let mut newer = asi("Cleric", 4);
        newer.source = "XPHB".into();
        entries.push(newer);
        merge_repeated_features(&mut entries, |e| e.source == "XPHB");
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn features_that_differ_stay_apart() {
        let mut entries = vec![
            asi("Bard", 4),
            feature(
                "Sidekick",
                "PHB",
                4,
                json!(["At 4th level and again at 8th, the sidekick improves."]),
            ),
        ];
        merge_repeated_features(&mut entries, not_2024);
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|e| e.aliases.is_empty()));
    }
}
