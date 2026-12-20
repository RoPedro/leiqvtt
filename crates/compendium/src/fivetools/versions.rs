//! `_versions`: one entry that describes several variants of itself ("Magic Initiate"
//! with Cleric, Druid and Wizard versions; a monster with its variant forms). 5etools
//! builds them when it shows the parent; here they become entries of their own at import
//! time, so they can be searched, linked and added to sheets. A port of
//! `DataUtil.generic.getVersions` and `DataUtil.monster._getAdditionalVersionsData`
//! (MIT, 5etools contributors).

use serde_json::{Map, Value, json};

use super::copy::apply_copy;
use super::json::walk_strings;

/// Every version of `parent` (already resolved), or why one couldn't be built.
pub(crate) fn expand(
    parent: &Value,
    templates: &[Value],
    preserve_extra: &[&str],
    is_monster: bool,
) -> Vec<Result<Value, String>> {
    let mut versions: Vec<Value> = parent
        .get("_versions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if is_monster {
        versions.extend(monster_variant_versions(parent));
    }
    if versions.is_empty() {
        return Vec::new();
    }

    let mut base = parent.clone();
    if let Some(object) = base.as_object_mut() {
        for prop in ["_versions", "hasToken", "hasFluff", "hasFluffImages"] {
            object.shift_remove(prop);
        }
    }

    let mut out = Vec::new();
    for version in versions {
        let concrete: Vec<Value> = match (version.get("_abstract"), version.get("_implementations"))
        {
            (Some(abstract_), Some(Value::Array(impls))) if !impls.is_empty() => impls
                .iter()
                .map(|implementation| from_template(abstract_, implementation))
                .collect(),
            _ => vec![as_copy(version)],
        };
        for version in concrete {
            let mut parent_copy = base.clone();
            drop_own_source(&mut parent_copy, version.get("source"));
            let built = apply_copy(parent_copy, version, templates, preserve_extra).map(|mut v| {
                if let Some(object) = v.as_object_mut() {
                    // A null in the version removes the parent's field ("variant": null).
                    object.retain(|_, value| !value.is_null());
                    object.insert(
                        "versionOf".into(),
                        json!({ "name": parent.get("name"), "source": parent.get("source") }),
                    );
                }
                v
            });
            out.push(built.map_err(|why| format!("version: {why}")));
        }
    }
    out
}

/// `_mod`, `_templates` and `_preserve` move into a `_copy`, as `apply_copy` expects;
/// everything of the parent is kept unless the version says otherwise.
fn as_copy(mut version: Value) -> Value {
    if let Some(object) = version.as_object_mut() {
        let mut copy = Map::new();
        copy.insert(
            "_mod".into(),
            object.shift_remove("_mod").unwrap_or(Value::Null),
        );
        if let Some(templates) = object.shift_remove("_templates") {
            copy.insert("_templates".into(), templates);
        }
        copy.insert(
            "_preserve".into(),
            object
                .shift_remove("_preserve")
                .unwrap_or_else(|| json!({"*": true})),
        );
        copy.retain(|_, v| !v.is_null());
        object.insert("_copy".into(), Value::Object(copy));
    }
    version
}

/// `_abstract` + one `_implementations` item: `{{variable}}`s filled, then its fields.
fn from_template(abstract_: &Value, implementation: &Value) -> Value {
    let mut template = as_copy(abstract_.clone());
    let mut implementation = implementation.clone();
    if let Some(Value::Object(variables)) = implementation
        .as_object_mut()
        .and_then(|o| o.shift_remove("_variables"))
    {
        walk_strings(&mut template, &mut |s| {
            let mut out = String::with_capacity(s.len());
            let mut rest = s;
            while let Some(start) = rest.find("{{") {
                let Some(len) = rest[start..].find("}}") else {
                    break;
                };
                out.push_str(&rest[..start]);
                let name = &rest[start + 2..start + len];
                match variables.get(name) {
                    Some(Value::String(v)) => out.push_str(v),
                    Some(other) => out.push_str(&other.to_string()),
                    None => out.push_str("undefined"),
                }
                rest = &rest[start + len + 2..];
            }
            out.push_str(rest);
            out
        });
    }
    if let (Some(target), Value::Object(fields)) = (template.as_object_mut(), implementation) {
        target.extend(fields);
    }
    template
}

/// A version from another book shouldn't list that book as one of its other sources.
fn drop_own_source(parent: &mut Value, source: Option<&Value>) {
    let (Some(object), Some(source)) = (parent.as_object_mut(), source) else {
        return;
    };
    for prop in ["additionalSources", "otherSources", "referenceSources"] {
        if let Some(Value::Array(list)) = object.get_mut(prop) {
            list.retain(|meta| meta.get("source") != Some(source));
            if list.is_empty() {
                object.shift_remove(prop);
            }
        }
    }
}

/// Monster variants marked `_version` ("Dinosaur Spirit" forms) are versions too: the
/// variant's block is appended to the named list (`addAs`) or its headed entries are
/// (`addHeadersAs`).
fn monster_variant_versions(monster: &Value) -> Vec<Value> {
    let Some(variants) = monster.get("variant").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for variant in variants {
        let Some(info) = variant.get("_version") else {
            continue;
        };
        let name = info
            .get("name")
            .or_else(|| variant.get("name"))
            .cloned()
            .unwrap_or(Value::Null);
        let source = info
            .get("source")
            .or_else(|| variant.get("source"))
            .or_else(|| monster.get("source"))
            .cloned()
            .unwrap_or(Value::Null);
        let mut version = json!({ "name": name, "source": source, "variant": null });
        if let Some(target) = info.get("addAs").and_then(Value::as_str) {
            let mut block = variant.clone();
            if let Some(object) = block.as_object_mut() {
                for prop in ["_version", "type", "source", "page"] {
                    object.shift_remove(prop);
                }
            }
            version["_mod"] = json!({ target: { "mode": "appendArr", "items": block } });
        } else if let Some(target) = info.get("addHeadersAs").and_then(Value::as_str) {
            let headed: Vec<Value> = variant
                .get("entries")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|e| e.get("name").is_some() && e.get("entries").is_some())
                .map(|e| {
                    let mut e = e.clone();
                    if let Some(object) = e.as_object_mut() {
                        object.shift_remove("type");
                        object.shift_remove("source");
                    }
                    e
                })
                .collect();
            version["_mod"] = json!({ target: { "mode": "appendArr", "items": headed } });
        } else {
            continue;
        }
        out.push(version);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_basic_versions_like_magic_initiate() {
        let feat = json!({"name": "Magic Initiate", "source": "XPHB", "page": 201,
            "entries": [{"name": "Two Cantrips", "entries": ["From a spell list."]}, "Repeatable."],
            "_versions": [{"name": "Magic Initiate; Cleric", "source": "XPHB",
                "_mod": {"entries": {"mode": "replaceArr", "replace": "Two Cantrips",
                    "items": {"name": "Two Cantrips", "entries": ["From the Cleric list."]}}}}]});
        let versions = expand(&feat, &[], &[], false);
        assert_eq!(versions.len(), 1);
        let cleric = versions[0].as_ref().unwrap();
        assert_eq!(cleric["name"], "Magic Initiate; Cleric");
        assert_eq!(cleric["entries"][0]["entries"][0], "From the Cleric list.");
        assert_eq!(cleric["entries"][1], "Repeatable.", "the rest is inherited");
        assert_eq!(cleric["page"], 201);
        assert_eq!(cleric["versionOf"]["name"], "Magic Initiate");
        assert!(cleric.get("_versions").is_none());
    }

    #[test]
    fn expands_abstract_versions_with_variables() {
        let race = json!({"name": "Dragonborn", "source": "TST", "entries": ["Breath."],
            "_versions": [{"_abstract": {"name": "Dragonborn ({{color}})", "source": "TST",
                "_mod": {"entries": {"mode": "appendArr", "items": "Your breath is {{damageType}}."}}},
              "_implementations": [
                {"_variables": {"color": "Red", "damageType": "fire"}},
                {"_variables": {"color": "Blue", "damageType": "lightning"}}]}]});
        let versions: Vec<Value> = expand(&race, &[], &[], false)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0]["name"], "Dragonborn (Red)");
        assert_eq!(versions[1]["entries"][1], "Your breath is lightning.");
    }

    #[test]
    fn monster_variant_blocks_become_versions() {
        let monster = json!({"name": "Spirit", "source": "TST", "action": [{"name": "Hit", "entries": ["1d6"]}],
            "variant": [{"type": "variant", "name": "Fiery Spirit", "_version": {"name": "Spirit (Fiery)", "addAs": "trait"},
                "entries": ["Burns."]}]});
        let versions = expand(&monster, &[], &[], true);
        let fiery = versions[0].as_ref().unwrap();
        assert_eq!(fiery["name"], "Spirit (Fiery)");
        assert_eq!(fiery["trait"][0]["name"], "Fiery Spirit");
        assert!(fiery.get("variant").is_none());
    }
}
