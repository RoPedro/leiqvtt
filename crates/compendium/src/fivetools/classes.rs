//! Classes (`class/index.json` → `class/class-*.json`): classes, subclasses, class
//! features and subclass features. Feature names repeat ("Ability Score Improvement" at
//! many levels of many classes), so these kinds are keyed like 5etools' own references:
//! `name|class|class source|level|source` and, for subclass features,
//! `name|class|class source|subclass|subclass source|level|source`.

use serde_json::Value;

use crate::ClassRef;

fn field<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value.get(key).and_then(Value::as_str)
}

/// A class source left empty in references means the PHB.
fn class_source(value: &Value) -> &str {
    field(value, "classSource")
        .filter(|s| !s.is_empty())
        .unwrap_or("PHB")
}

fn join_lower(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|p| p.trim().to_lowercase())
        .collect::<Vec<_>>()
        .join("|")
}

fn level(value: &Value) -> Option<String> {
    value
        .get("level")
        .and_then(Value::as_i64)
        .map(|l| l.to_string())
}

pub(crate) fn subclass_key(value: &Value) -> Option<String> {
    Some(join_lower(&[
        field(value, "shortName").or_else(|| field(value, "name"))?,
        field(value, "className")?,
        class_source(value),
        field(value, "source")?,
    ]))
}

pub(crate) fn class_feature_key(value: &Value) -> Option<String> {
    Some(join_lower(&[
        field(value, "name")?,
        field(value, "className")?,
        class_source(value),
        &level(value)?,
        field(value, "source")?,
    ]))
}

pub(crate) fn subclass_feature_key(value: &Value) -> Option<String> {
    Some(join_lower(&[
        field(value, "name")?,
        field(value, "className")?,
        class_source(value),
        field(value, "subclassShortName")?,
        field(value, "subclassSource")?,
        &level(value)?,
        field(value, "source")?,
    ]))
}

/// Which class (and subclass, and level) a subclass or feature belongs to. A subclass
/// is its own subclass: its short name and source.
pub(crate) fn class_ref(value: &Value, is_subclass: bool) -> ClassRef {
    let owned = |key: &str| field(value, key).map(str::to_owned);
    ClassRef {
        class_name: field(value, "className").unwrap_or("").to_owned(),
        class_source: class_source(value).to_owned(),
        subclass_short_name: if is_subclass {
            owned("shortName").or_else(|| owned("name"))
        } else {
            owned("subclassShortName")
        },
        subclass_source: if is_subclass {
            owned("source")
        } else {
            owned("subclassSource")
        },
        level: value.get("level").and_then(Value::as_i64),
    }
}

/// The kind of action a Foundry entry's first usable activity takes: `action`, `bonus` or
/// `reaction`. Its other values (rests, "special", triggers) aren't costs on a turn.
pub(crate) fn activation(value: &Value) -> Option<&'static str> {
    value.get("activities")?.as_array()?.iter().find_map(|a| {
        match a.get("activation")?.get("type")?.as_str()? {
            "action" => Some("action"),
            "bonus" => Some("bonus"),
            "reaction" => Some("reaction"),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keys_tell_repeated_feature_names_apart() {
        let asi4 = json!({"name": "Ability Score Improvement", "source": "PHB", "className": "Bard", "classSource": "PHB", "level": 4});
        let asi8 = json!({"name": "Ability Score Improvement", "source": "PHB", "className": "Bard", "classSource": "PHB", "level": 8});
        assert_eq!(
            class_feature_key(&asi4).unwrap(),
            "ability score improvement|bard|phb|4|phb"
        );
        assert_ne!(class_feature_key(&asi4), class_feature_key(&asi8));
        // An empty class source means the PHB, as in 5etools references.
        let jack = json!({"name": "Jack of All Trades", "source": "PHB", "className": "Bard", "classSource": "", "level": 2});
        assert_eq!(
            class_feature_key(&jack).unwrap(),
            "jack of all trades|bard|phb|2|phb"
        );
    }

    #[test]
    fn activation_is_the_first_one_that_costs_something() {
        let activities = |types: &[&str]| {
            let list: Vec<Value> = types
                .iter()
                .map(|t| json!({"activation": {"type": t}}))
                .collect();
            json!({"activities": list})
        };
        assert_eq!(
            activation(&activities(&["special", "bonus", "action"])),
            Some("bonus")
        );
        assert_eq!(activation(&activities(&["shortRest", ""])), None);
        assert_eq!(
            activation(&json!({"activities": [{}, {"activation": {"type": "reaction"}}]})),
            Some("reaction")
        );
        assert_eq!(activation(&json!({})), None);
    }

    #[test]
    fn subclass_and_subclass_feature_refs() {
        let lore = json!({"name": "College of Lore", "shortName": "Lore", "source": "PHB", "className": "Bard", "classSource": "PHB"});
        assert_eq!(subclass_key(&lore).unwrap(), "lore|bard|phb|phb");
        let r = class_ref(&lore, true);
        assert_eq!(r.subclass_short_name.as_deref(), Some("Lore"));
        assert_eq!(r.subclass_source.as_deref(), Some("PHB"));
        assert_eq!(r.level, None);

        let peerless = json!({"name": "Peerless Skill", "source": "PHB", "className": "Bard", "classSource": "PHB",
            "subclassShortName": "Lore", "subclassSource": "PHB", "level": 14});
        assert_eq!(
            subclass_feature_key(&peerless).unwrap(),
            "peerless skill|bard|phb|lore|phb|14|phb"
        );
        let r = class_ref(&peerless, false);
        assert_eq!(r.level, Some(14));
        assert_eq!(r.subclass_short_name.as_deref(), Some("Lore"));
    }
}
