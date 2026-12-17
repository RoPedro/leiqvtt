//! Summary fields pulled out of resolved entries, for filtering and token setup.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::variables::cr_number;
use crate::{MonsterDetails, SpellClass, SpellDetails, strip_tags};

static SENSE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(darkvision|blindsight|tremorsense|truesight)\s+(\d+)\s*(?:ft|feet)").ok()
});

fn int(value: Option<&Value>) -> Option<i64> {
    value.and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
}

pub(crate) fn monster(data: &Value) -> MonsterDetails {
    let mut details =
        MonsterDetails {
            cr: cr_number(data.get("cr")),
            cr_text: match data.get("cr") {
                Some(Value::String(text)) => Some(text.clone()),
                Some(Value::Object(object)) => {
                    object.get("cr").and_then(Value::as_str).map(str::to_owned)
                }
                _ => None,
            },
            size: data
                .pointer("/size/0")
                .and_then(Value::as_str)
                .map(str::to_owned),
            creature_type: match data.get("type") {
                Some(Value::String(text)) => Some(text.clone()),
                Some(Value::Object(object)) => match object.get("type") {
                    Some(Value::String(text)) => Some(text.clone()),
                    Some(Value::Object(choice)) => choice
                        .get("choose")
                        .and_then(Value::as_array)
                        .map(|options| {
                            options
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join("/")
                        }),
                    _ => None,
                },
                _ => None,
            },
            ac: data
                .get("ac")
                .and_then(|ac| ac.as_array())
                .and_then(|list| {
                    list.iter()
                        .find_map(|entry| int(Some(entry)).or_else(|| int(entry.get("ac"))))
                }),
            hp_average: int(data.pointer("/hp/average")),
            hp_formula: data
                .pointer("/hp/formula")
                .and_then(Value::as_str)
                .map(str::to_owned),
            speed_walk: match data.pointer("/speed/walk") {
                Some(Value::Object(object)) => int(object.get("number")),
                other => int(other),
            },
            passive_perception: int(data.get("passive")),
            is_npc: data.get("isNpc").and_then(Value::as_bool).unwrap_or(false),
            ..MonsterDetails::default()
        };
    if let (Some(re), Some(senses)) = (SENSE.as_ref(), data.get("senses").and_then(Value::as_array))
    {
        for sense in senses.iter().filter_map(Value::as_str) {
            for caps in re.captures_iter(&strip_tags(sense)) {
                let range = caps.get(2).and_then(|m| m.as_str().parse().ok());
                let slot = match caps.get(1).map(|m| m.as_str().to_lowercase()).as_deref() {
                    Some("darkvision") => &mut details.darkvision,
                    Some("blindsight") => &mut details.blindsight,
                    Some("tremorsense") => &mut details.tremorsense,
                    _ => &mut details.truesight,
                };
                *slot = (*slot).max(range);
            }
        }
    }
    details
}

pub(crate) fn spell(data: &Value, classes: Vec<SpellClass>) -> SpellDetails {
    SpellDetails {
        level: int(data.get("level")).unwrap_or(0),
        school: data
            .get("school")
            .and_then(Value::as_str)
            .map(str::to_owned),
        ritual: data
            .pointer("/meta/ritual")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        concentration: data
            .get("duration")
            .and_then(Value::as_array)
            .is_some_and(|list| {
                list.iter()
                    .any(|d| d.get("concentration").and_then(Value::as_bool) == Some(true))
            }),
        classes,
    }
}

/// Class lists from `generated/gendata-spell-source-lookup.json`:
/// `{ source: { spell: { "class": { classSource: { ClassName: … } } } } }` (all lower case
/// except the class names).
pub(crate) fn spell_classes(lookup: Option<&Value>, name: &str, source: &str) -> Vec<SpellClass> {
    let mut classes: Vec<SpellClass> = lookup
        .and_then(|l| l.get(source.to_lowercase()))
        .and_then(|s| s.get(name.to_lowercase()))
        .and_then(|spell| spell.get("class"))
        .and_then(Value::as_object)
        .map(|by_source| {
            by_source
                .iter()
                .flat_map(|(class_source, names)| {
                    names
                        .as_object()
                        .into_iter()
                        .flatten()
                        .map(move |(class, _)| SpellClass {
                            name: class.clone(),
                            source: class_source.clone(),
                        })
                })
                .collect()
        })
        .unwrap_or_default();
    classes.sort();
    classes
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn monster_summary() {
        let d = monster(&json!({
            "cr": {"cr": "1/2", "lair": "1"}, "size": ["L", "H"],
            "type": {"type": {"choose": ["beast", "monstrosity"]}, "tags": ["x"]},
            "ac": [{"special": "varies"}, {"ac": 13, "from": ["natural armor"]}],
            "hp": {"average": 22, "formula": "4d10"},
            "speed": {"walk": {"number": 30, "condition": "(in bear form)"}},
            "senses": ["{@sense darkvision|XPHB} 60 ft.", "blindsight 10 ft. (blind beyond this radius)"],
            "passive": 11, "isNpc": true
        }));
        assert_eq!(d.cr, Some(0.5));
        assert_eq!(d.cr_text.as_deref(), Some("1/2"));
        assert_eq!(d.size.as_deref(), Some("L"));
        assert_eq!(d.creature_type.as_deref(), Some("beast/monstrosity"));
        assert_eq!(d.ac, Some(13));
        assert_eq!((d.hp_average, d.speed_walk), (Some(22), Some(30)));
        assert_eq!(
            (d.darkvision, d.blindsight, d.truesight),
            (Some(60), Some(10), None)
        );
        assert!(d.is_npc);
    }

    #[test]
    fn spell_summary_and_classes() {
        let lookup = json!({"tst": {"test bolt": {"class": {"TST": {"Wizard": true, "Bard": true}, "HB": {"Mage": {"definedInSources": ["HB"]}}}}}});
        let classes = spell_classes(Some(&lookup), "Test Bolt", "TST");
        assert_eq!(
            classes.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["Bard", "Mage", "Wizard"]
        );
        let d = spell(
            &json!({"level": 3, "school": "V", "meta": {"ritual": true}, "duration": [{"type": "timed", "concentration": true}]}),
            classes,
        );
        assert_eq!(
            (d.level, d.school.as_deref(), d.ritual, d.concentration),
            (3, Some("V"), true, true)
        );
    }
}
