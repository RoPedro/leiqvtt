//! Which other entries an entry is made of. A class is mostly a list of its features by
//! level, a subclass a list of its subclass features, and features point at more features
//! (`refClassFeature`, `refSubclassFeature`). To show an entry whole, its reader needs
//! those too: this lists them as `(kind code, key)`, with keys built exactly as the
//! importer stores them.

use serde_json::Value;

/// A reference to an entry: its kind code and stored key.
pub type Reference = (&'static str, String);

fn parts(reference: &str) -> Vec<String> {
    reference
        .split('|')
        .map(|p| p.trim().to_lowercase())
        .collect()
}

fn part(parts: &[String], index: usize) -> &str {
    parts.get(index).map(String::as_str).unwrap_or("")
}

fn or<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() { fallback } else { value }
}

/// `Name|Class|ClassSource|Level|Source` → the class feature's key. A blank class
/// source means the PHB; a blank feature source means the class's.
pub fn class_feature_key(reference: &str) -> Option<String> {
    let p = parts(reference);
    let (name, class, level) = (part(&p, 0), part(&p, 1), part(&p, 3));
    if name.is_empty() || class.is_empty() || level.is_empty() {
        return None;
    }
    let class_source = or(part(&p, 2), "phb");
    let source = or(part(&p, 4), class_source);
    Some([name, class, class_source, level, source].join("|"))
}

/// `Name|Class|ClassSource|Subclass|SubclassSource|Level|Source` → the subclass
/// feature's key. Blank sources default like 5etools: PHB, then the subclass's.
pub fn subclass_feature_key(reference: &str) -> Option<String> {
    let p = parts(reference);
    let (name, class, short, level) = (part(&p, 0), part(&p, 1), part(&p, 3), part(&p, 5));
    if name.is_empty() || class.is_empty() || short.is_empty() || level.is_empty() {
        return None;
    }
    let class_source = or(part(&p, 2), "phb");
    let subclass_source = or(part(&p, 4), "phb");
    let source = or(part(&p, 6), subclass_source);
    Some(
        [
            name,
            class,
            class_source,
            short,
            subclass_source,
            level,
            source,
        ]
        .join("|"),
    )
}

/// The entries `data` (of kind `kind`) is made of, in reading order, without repeats.
pub fn referenced(kind: &str, data: &Value) -> Vec<Reference> {
    let mut out: Vec<Reference> = Vec::new();
    let mut push = |reference: Option<Reference>| {
        if let Some(reference) = reference
            && !out.contains(&reference)
        {
            out.push(reference);
        }
    };
    let list = |field: &str| -> Vec<String> {
        data.get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| match item {
                Value::String(s) => Some(s.clone()),
                Value::Object(o) => o
                    .get("classFeature")
                    .or_else(|| o.get("subclassFeature"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                _ => None,
            })
            .collect()
    };
    match kind {
        "class" => {
            for reference in list("classFeatures") {
                push(class_feature_key(&reference).map(|k| ("class_feature", k)));
            }
        }
        "subclass" => {
            for reference in list("subclassFeatures") {
                push(subclass_feature_key(&reference).map(|k| ("subclass_feature", k)));
            }
        }
        _ => {}
    }
    let mut nested = Vec::new();
    collect_refs(data, &mut nested);
    for reference in nested {
        push(Some(reference));
    }
    out
}

fn collect_refs(value: &Value, out: &mut Vec<Reference>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| collect_refs(item, out)),
        Value::Object(object) => {
            match object.get("type").and_then(Value::as_str) {
                Some("refClassFeature") => {
                    if let Some(key) = object
                        .get("classFeature")
                        .and_then(Value::as_str)
                        .and_then(class_feature_key)
                    {
                        out.push(("class_feature", key));
                    }
                }
                Some("refSubclassFeature") => {
                    if let Some(key) = object
                        .get("subclassFeature")
                        .and_then(Value::as_str)
                        .and_then(subclass_feature_key)
                    {
                        out.push(("subclass_feature", key));
                    }
                }
                _ => {}
            }
            for field in ["entries", "entry", "items"] {
                if let Some(child) = object.get(field) {
                    collect_refs(child, out);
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

    #[test]
    fn builds_keys_like_the_importer() {
        assert_eq!(
            class_feature_key("Action Surge|Fighter||2").as_deref(),
            Some("action surge|fighter|phb|2|phb")
        );
        assert_eq!(
            class_feature_key("Martial Versatility|Fighter||4|TCE").as_deref(),
            Some("martial versatility|fighter|phb|4|tce")
        );
        assert_eq!(
            subclass_feature_key("Warding Maneuver|Fighter||Cavalier|XGE|7").as_deref(),
            Some("warding maneuver|fighter|phb|cavalier|xge|7|xge")
        );
        assert_eq!(class_feature_key("Broken"), None);
    }

    #[test]
    fn a_class_is_its_features_and_a_subclass_its_subclass_features() {
        let class = json!({"classFeatures": [
            "Second Wind|Fighter||1",
            {"classFeature": "Martial Archetype|Fighter||3", "gainSubclassFeature": true}
        ]});
        assert_eq!(
            referenced("class", &class),
            [
                ("class_feature", "second wind|fighter|phb|1|phb".to_owned()),
                (
                    "class_feature",
                    "martial archetype|fighter|phb|3|phb".to_owned()
                ),
            ]
        );
        let subclass = json!({"subclassFeatures": [
            "Cavalier|Fighter||Cavalier|XGE|3", "Hold the Line|Fighter||Cavalier|XGE|10"
        ]});
        assert_eq!(referenced("subclass", &subclass).len(), 2);
    }

    #[test]
    fn features_include_the_features_they_point_at() {
        let feature = json!({"entries": ["Intro.", {"type": "refSubclassFeature",
            "subclassFeature": "Born to the Saddle|Fighter||Cavalier|XGE|3"},
            {"type": "options", "entries": [{"type": "refClassFeature", "classFeature": "Rage|Barbarian||1"}]}]});
        assert_eq!(
            referenced("subclass_feature", &feature),
            [
                (
                    "subclass_feature",
                    "born to the saddle|fighter|phb|cavalier|xge|3|xge".to_owned()
                ),
                ("class_feature", "rage|barbarian|phb|1|phb".to_owned()),
            ]
        );
    }
}
