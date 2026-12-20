//! Races (species): `races.json` holds races and, separately, subraces that name their
//! parent (`raceName`, `raceSource`). 5etools shows each subrace as its own race, merged
//! with the parent ("Elf (High)"), plus the parent itself. A port of
//! `Renderer.race._getMergedSubrace` and `getSubraceName` (MIT, 5etools contributors).

use serde_json::{Map, Value};

/// "Elf" + "High" → "Elf (High)"; "Tiefling (Variant)" + "Feral" → "Tiefling (Variant; Feral)".
pub(crate) fn subrace_name(race: &str, subrace: Option<&str>) -> String {
    let Some(subrace) = subrace else {
        return race.to_owned();
    };
    if let Some(open) = race.find('(')
        && race.ends_with(')')
    {
        let inner = &race[open + 1..race.len() - 1];
        return format!("{}({inner}; {subrace})", &race[..open]);
    }
    format!("{race} ({subrace})")
}

fn overwrites(subrace: &Value, prop: &str) -> bool {
    subrace
        .get("overwrite")
        .and_then(|o| o.get(prop))
        .is_some_and(|v| v.as_bool().unwrap_or(true))
}

/// The race as it reads with `subrace` applied. Errors name what couldn't be merged.
pub(crate) fn merge_subrace(race: &Value, subrace: &Value) -> Result<Value, String> {
    let mut out = race.as_object().cloned().ok_or("race is not an object")?;
    let mut sub = subrace
        .as_object()
        .cloned()
        .ok_or("subrace is not an object")?;
    for prop in [
        "subraces",
        "srd",
        "srd52",
        "basicRules",
        "basicRules2024",
        "_versions",
        "hasFluff",
        "hasFluffImages",
        "reprintedAs",
    ] {
        out.remove(prop);
    }
    for prop in ["raceName", "raceSource", "overwrite"] {
        sub.remove(prop);
    }
    out.insert(
        "baseName".into(),
        race.get("name").cloned().unwrap_or(Value::Null),
    );
    out.insert(
        "baseSource".into(),
        race.get("source").cloned().unwrap_or(Value::Null),
    );
    if sub.get("source").is_none_or(Value::is_null)
        && let Some(source) = race.get("source")
    {
        sub.insert("source".into(), source.clone());
    }

    if let Some(Value::String(name)) = sub.remove("name") {
        let base = race.get("name").and_then(Value::as_str).unwrap_or("");
        out.insert("subraceName".into(), Value::String(name.clone()));
        out.insert(
            "name".into(),
            Value::String(subrace_name(base, Some(&name))),
        );
    }

    if let Some(Value::Array(abilities)) = sub.remove("ability") {
        let mut merged = match out.get("ability") {
            Some(Value::Array(own)) if !overwrites(subrace, "ability") => own.clone(),
            _ => vec![Value::Object(Map::new()); abilities.len()],
        };
        if merged.len() != abilities.len() {
            return Err("race and subrace ability lists differ in length".into());
        }
        for (target, more) in merged.iter_mut().zip(abilities) {
            if let (Some(target), Value::Object(more)) = (target.as_object_mut(), more) {
                target.extend(more);
            }
        }
        out.insert("ability".into(), Value::Array(merged));
    }

    if let Some(Value::Array(entries)) = sub.remove("entries") {
        let mut own = match out.remove("entries") {
            Some(Value::Array(own)) => own,
            _ => Vec::new(),
        };
        for entry in entries {
            let target = entry
                .get("data")
                .and_then(|d| d.get("overwrite"))
                .and_then(Value::as_str)
                .map(|n| n.trim().to_lowercase());
            let index = target.and_then(|t| {
                own.iter().position(|e| {
                    e.get("name")
                        .and_then(Value::as_str)
                        .is_some_and(|n| n.trim().to_lowercase() == t)
                })
            });
            match index {
                Some(i) => own[i] = entry,
                None => own.push(entry),
            }
        }
        out.insert("entries".into(), Value::Array(own));
    }

    for prop in ["traitTags", "languageProficiencies"] {
        if let Some(Value::Array(more)) = sub.remove(prop) {
            let merged = match out.remove(prop) {
                Some(Value::Array(mut own)) if !overwrites(subrace, prop) => {
                    own.extend(more);
                    own
                }
                _ => more,
            };
            out.insert(prop.into(), Value::Array(merged));
        }
    }

    if let Some(Value::Array(more)) = sub.remove("skillProficiencies") {
        let merged = match out.remove("skillProficiencies") {
            Some(Value::Array(own)) if !overwrites(subrace, "skillProficiencies") => {
                if own.len() != 1 || more.len() != 1 {
                    return Err("can't merge skill proficiency choices".into());
                }
                let mut first = own[0].as_object().cloned().unwrap_or_default();
                first.extend(more[0].as_object().cloned().unwrap_or_default());
                vec![Value::Object(first)]
            }
            _ => more,
        };
        out.insert("skillProficiencies".into(), Value::Array(merged));
    }

    // Everything else: the subrace's value wins; a null removes the field.
    for (prop, value) in sub {
        out.insert(prop, value);
    }
    out.retain(|_, v| !v.is_null());
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_subraces_like_5etools() {
        assert_eq!(subrace_name("Elf", Some("High")), "Elf (High)");
        assert_eq!(
            subrace_name("Tiefling (Variant)", Some("Feral")),
            "Tiefling (Variant; Feral)"
        );
        assert_eq!(subrace_name("Human", None), "Human");
    }

    #[test]
    fn merges_abilities_entries_and_overwrites() {
        let elf = json!({"name": "Elf", "source": "PHB", "srd": true,
            "ability": [{"dex": 2}],
            "entries": [{"name": "Darkvision", "entries": ["60 ft."]}, {"name": "Languages", "entries": ["Elvish"]}],
            "languageProficiencies": [{"common": true, "elvish": true}]});
        let high = json!({"name": "High", "source": "PHB", "raceName": "Elf", "raceSource": "PHB",
            "ability": [{"int": 1}],
            "entries": [{"name": "Cantrip", "entries": ["One wizard cantrip."]},
                {"name": "Languages", "entries": ["Elvish and one more."], "data": {"overwrite": "Languages"}}],
            "languageProficiencies": [{"anyStandard": 1}]});
        let merged = merge_subrace(&elf, &high).unwrap();
        assert_eq!(merged["name"], "Elf (High)");
        assert_eq!(merged["baseName"], "Elf");
        assert_eq!(merged["ability"], json!([{"dex": 2, "int": 1}]));
        let entries = merged["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 3, "Languages replaced, Cantrip added");
        assert_eq!(entries[1]["entries"][0], "Elvish and one more.");
        assert_eq!(merged["languageProficiencies"].as_array().unwrap().len(), 2);
        assert!(merged.get("srd").is_none());
        assert!(merged.get("raceName").is_none());
    }
}
