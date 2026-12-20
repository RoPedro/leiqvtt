//! Items: mundane base items (`items-base.json`), magic and named items (`items.json`),
//! generic magic variants (`magicvariants.json`) and the specific items 5etools builds from
//! them ("+1 Weapon" × "Longsword" = "+1 Longsword"). The generation is a port of
//! 5etools' `Renderer.item._createSpecificVariants` (MIT, 5etools contributors).

use std::collections::HashMap;

use serde_json::{Map, Value};

use super::json::walk_strings;
use crate::{ItemDetails, entry_key};

/// Fills the generic variant's own fields from `inherits` (`_genericVariants_addInheritedPropertiesToSelf`),
/// so it shows a source, page and rarity like any item.
pub(crate) fn finish_generic_variant(variant: &mut Value) {
    let Some(inherits) = variant.get("inherits").and_then(Value::as_object).cloned() else {
        return;
    };
    let Some(target) = variant.as_object_mut() else {
        return;
    };
    for (prop, value) in &inherits {
        if matches!(
            prop.as_str(),
            "entries" | "propertyAdd" | "namePrefix" | "nameSuffix" | "propertyRemove"
        ) {
            continue;
        }
        if value.is_null() {
            target.remove(prop);
            continue;
        }
        match (target.get_mut(prop), value) {
            (Some(Value::Array(existing)), Value::Array(more)) => {
                existing.extend(more.iter().cloned())
            }
            _ => {
                target.insert(prop.clone(), value.clone());
            }
        }
    }
    if !target.contains_key("entries")
        && let Some(entries) = inherits.get("entries")
    {
        let mut entries = entries.clone();
        apply_properties(&mut entries, &inherits_props(&inherits, None));
        target.insert("entries".into(), entries);
    }
    if let Some(Value::Array(add)) = inherits.get("propertyAdd") {
        let property = target
            .entry("property")
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(property) = property {
            property.extend(add.iter().cloned());
        }
    }
}

/// The source a generic variant's `_copy` refers to it by (it lives in `inherits`).
pub(crate) fn variant_key(value: &Value) -> Option<String> {
    let name = value.get("name")?.as_str()?;
    let source = value
        .get("source")
        .or_else(|| value.get("inherits")?.get("source"))?
        .as_str()?;
    Some(entry_key(name, source))
}

/// Every specific item built from `bases` × `variants` (generic variants already finished).
pub(crate) fn specific_variants(bases: &[Value], variants: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for base in bases {
        if base.get("packContents").is_some() {
            continue; // "Arrows (20)" and other packs
        }
        for variant in variants {
            if !edition_match(base, variant) || !requires_match(base, variant) {
                continue;
            }
            if let Some(excludes) = variant.get("excludes")
                && matches_requirements(base, excludes, false)
            {
                continue;
            }
            if let Some(item) = specific_variant(base, variant) {
                out.push(item);
            }
        }
    }
    out
}

/// 2014 ("classic") and 2024 ("one") editions pair up so near-duplicates aren't generated:
/// a 2024 variant applies to 2024 or edition-less base items, and so on.
fn edition_match(base: &Value, variant: &Value) -> bool {
    let b = base.get("edition").and_then(Value::as_str);
    let v = variant.get("edition").and_then(Value::as_str);
    match (b, v) {
        (b, v) if b == v => true,
        (Some("classic"), _) => false,
        (None, _) => true,
        (Some("one"), v) => v != Some("classic"),
        _ => false,
    }
}

fn requires_match(base: &Value, variant: &Value) -> bool {
    variant
        .get("requires")
        .and_then(Value::as_array)
        .is_some_and(|all| all.iter().any(|r| matches_requirements(base, r, true)))
}

/// `_createSpecificVariants_isRequiresExcludesMatch`: with `every`, all keys must match
/// (`requires`); without, any one (`excludes`).
fn matches_requirements(candidate: &Value, requirements: &Value, every: bool) -> bool {
    let Some(requirements) = requirements.as_object() else {
        return false;
    };
    if candidate.is_null() {
        return false;
    }
    for (key, requirement) in requirements {
        let value = candidate.get(key).unwrap_or(&Value::Null);
        let matched = match requirement {
            Value::Array(options) => match value {
                Value::Array(values) => values.iter().any(|v| options.contains(v)),
                v => options.contains(v),
            },
            Value::Object(_) => matches_requirements(value, requirement, every),
            r => match value {
                Value::Array(values) => values.contains(r),
                v => v == r,
            },
        };
        if every && !matched {
            return false;
        }
        if !every && matched {
            return true;
        }
    }
    every
}

fn specific_variant(base: &Value, variant: &Value) -> Option<Value> {
    let inherits = variant.get("inherits")?.as_object()?;
    let mut item = base.as_object()?.clone();
    let base_name = base.get("name")?.as_str()?;
    let base_source = base.get("source")?.as_str()?;

    // Magic items don't inherit the mundane price or the base's book metadata.
    for prop in [
        "value",
        "srd",
        "srd52",
        "basicRules",
        "basicRules2024",
        "page",
        "reprintedAs",
        "referenceSources",
        "hasFluff",
        "hasFluffImages",
    ] {
        item.remove(prop);
    }
    item.insert(
        "baseItem".into(),
        Value::String(format!("{base_name}|{base_source}")),
    );

    let mut props: Vec<(&String, &Value)> = inherits.iter().collect();
    // "Remove"s first, so a suffix can replace removed text.
    props.sort_by_key(|(k, _)| !k.contains("Remove"));
    let mut variant_entries = None;
    for (prop, value) in props {
        match prop.as_str() {
            "namePrefix" => prefix_name(&mut item, value, true),
            "nameSuffix" => prefix_name(&mut item, value, false),
            "nameRemove" => {
                if let (Some(Value::String(name)), Some(remove)) =
                    (item.get("name").cloned(), value.as_str())
                {
                    item.insert("name".into(), Value::String(name.replace(remove, "")));
                }
            }
            "entries" => {
                let mut entries = value.clone();
                apply_properties(&mut entries, &inherits_props(inherits, Some(base)));
                variant_entries = Some(entries);
            }
            "vulnerable" | "resist" | "immune" => {}
            "conditionImmune" => union_array(&mut item, prop, value),
            "weightExpression" | "valueExpression" => {
                if let Some(result) = value.as_str().and_then(|e| evaluate(e, base, &item)) {
                    let target = if prop == "weightExpression" {
                        "weight"
                    } else {
                        "value"
                    };
                    item.insert(target.into(), result);
                }
            }
            "barding" => {
                if let Some(t) = base.get("type") {
                    item.insert("bardingType".into(), t.clone());
                }
            }
            "propertyAdd" => union_array(&mut item, "property", value),
            "propertyRemove" => {
                if let (Some(Value::Array(property)), Value::Array(remove)) =
                    (item.get_mut("property"), value)
                {
                    property.retain(|p| !remove.contains(property_uid(p)));
                    if property.is_empty() {
                        item.remove("property");
                    }
                }
            }
            _ => {
                item.insert(prop.clone(), value.clone());
            }
        }
    }
    merge_damage_traits(&mut item, inherits);
    // The variant's text comes first, then the base item's own description.
    if let Some(Value::Array(mut entries)) = variant_entries {
        if let Some(Value::Array(own)) = item.get("entries") {
            entries.extend(own.iter().cloned());
        }
        item.insert("entries".into(), Value::Array(entries));
    }
    for prop in ["hasFluff", "hasFluffImages"] {
        if let Some(v) = variant.get(prop) {
            item.insert(prop.into(), v.clone());
        }
    }
    let mut generic = Map::new();
    generic.insert("name".into(), variant.get("name")?.clone());
    generic.insert("source".into(), variant.get("source")?.clone());
    item.insert("genericVariant".into(), Value::Object(generic));
    item.remove("inherits");
    item.remove("requires");
    item.remove("excludes");
    Some(Value::Object(item))
}

fn prefix_name(item: &mut Map<String, Value>, value: &Value, prefix: bool) {
    if let (Some(Value::String(name)), Some(add)) = (item.get("name").cloned(), value.as_str()) {
        let name = if prefix {
            format!("{add}{name}")
        } else {
            format!("{name}{add}")
        };
        item.insert("name".into(), Value::String(name));
    }
}

fn property_uid(p: &Value) -> &Value {
    p.get("uid").unwrap_or(p)
}

fn union_array(item: &mut Map<String, Value>, prop: &str, more: &Value) {
    let Value::Array(more) = more else { return };
    let list = item
        .entry(prop.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Value::Array(list) = list {
        for value in more {
            if !list.iter().any(|v| property_uid(v) == property_uid(value)) {
                list.push(value.clone());
            }
        }
    }
}

/// The variant's `vulnerable` / `resist` / `immune` replace the base's, and a damage type
/// is never in two of them (`_createSpecificVariants_mergeVulnerableResistImmune`).
fn merge_damage_traits(item: &mut Map<String, Value>, inherits: &Map<String, Value>) {
    const PROPS: [&str; 3] = ["vulnerable", "resist", "immune"];
    for prop in PROPS {
        let Some(value) = inherits.get(prop) else {
            continue;
        };
        if value.is_null() {
            item.remove(prop);
            continue;
        }
        let set: Vec<&str> = value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for other in PROPS.iter().filter(|o| **o != prop) {
            if let Some(Value::Array(list)) = item.get_mut(*other) {
                list.retain(|v| v.as_str().is_none_or(|s| !set.contains(&s)));
                if list.is_empty() {
                    item.remove(*other);
                }
            }
        }
        item.insert(prop.to_owned(), value.clone());
    }
}

/// `[[baseItem.value]] * 4`: one substitution, then `a op b` on whole numbers.
fn evaluate(expression: &str, base: &Value, item: &Map<String, Value>) -> Option<Value> {
    let start = expression.find("[[")?;
    let end = expression.find("]]")?;
    let path: Vec<&str> = expression[start + 2..end].split('.').collect();
    let source = match path.first() {
        Some(&"baseItem") => base.get(*path.get(1)?),
        Some(&"item") => item.get(*path.get(1)?),
        _ => item.get(*path.first()?),
    }?;
    let left = source.as_f64()?;
    let rest = expression[end + 2..].trim();
    let result = if rest.is_empty() {
        left
    } else {
        let (op, right) = rest.split_at(1);
        let right: f64 = right.trim().parse().ok()?;
        match op {
            "*" => left * right,
            "+" => left + right,
            "-" => left - right,
            "/" if right != 0.0 => left / right,
            _ => return None,
        }
    };
    if result.fract() == 0.0 {
        Some(Value::from(result as i64))
    } else {
        Some(Value::from(result))
    }
}

/// The values `{=prop}` placeholders in variant text read (`_getInjectableProps`).
fn inherits_props(inherits: &Map<String, Value>, base: Option<&Value>) -> Map<String, Value> {
    let mut props = Map::new();
    if let Some(base) = base {
        if let Some(name) = base.get("name") {
            props.insert("baseName".into(), name.clone());
        }
        if let Some(code) = base.get("dmgType").and_then(Value::as_str) {
            props.insert(
                "dmgType".into(),
                Value::String(damage_type(code).to_owned()),
            );
        }
    }
    for prop in [
        "bonusAc",
        "bonusWeapon",
        "bonusWeaponAttack",
        "bonusWeaponDamage",
        "bonusWeaponCritDamage",
        "bonusSpellAttack",
        "bonusSpellSaveDc",
        "bonusSavingThrow",
    ] {
        if let Some(v) = inherits.get(prop) {
            props.insert(prop.into(), v.clone());
        }
    }
    props
}

pub(crate) fn damage_type(code: &str) -> &str {
    match code {
        "A" => "acid",
        "B" => "bludgeoning",
        "C" => "cold",
        "F" => "fire",
        "O" => "force",
        "L" => "lightning",
        "N" => "necrotic",
        "P" => "piercing",
        "I" => "poison",
        "Y" => "psychic",
        "R" => "radiant",
        "S" => "slashing",
        "T" => "thunder",
        other => other,
    }
}

/// Replaces `{=prop}` and `{=prop/modifiers}` in every string (`Renderer.applyProperties`):
/// `l` lower, `u` upper, `t` title case, `a` the article "a"/"an" for the value.
/// Placeholders whose value is missing stay as they are.
pub(crate) fn apply_properties(value: &mut Value, props: &Map<String, Value>) {
    walk_strings(value, &mut |s| {
        if !s.contains("{=") {
            return s.to_owned();
        }
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(start) = rest.find("{=") {
            out.push_str(&rest[..start]);
            let Some(len) = rest[start..].find('}') else {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            };
            let inner = &rest[start + 2..start + len];
            let (path, modifiers) = inner.split_once('/').unwrap_or((inner, ""));
            match props.get(path) {
                Some(value) => out.push_str(&format_property(value, modifiers)),
                None => out.push_str(&rest[start..=start + len]),
            }
            rest = &rest[start + len + 1..];
        }
        out.push_str(rest);
        out
    });
}

fn format_property(value: &Value, modifiers: &str) -> String {
    let mut text = match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    for modifier in ["l", "t", "u", "a"] {
        if !modifiers.contains(modifier) {
            continue;
        }
        text = match modifier {
            "l" => text.to_lowercase(),
            "u" => text.to_uppercase(),
            "t" => title_case(&text),
            _ => {
                let vowel = text
                    .chars()
                    .next()
                    .is_some_and(|c| "aeiou".contains(c.to_ascii_lowercase()));
                if vowel { "an" } else { "a" }.to_owned()
            }
        };
    }
    text
}

fn title_case(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Replaces each `{#itemEntry Name|Source}` line in an item's text with that shared text,
/// its `{{item.path}}` placeholders filled from the item (`Renderer.utils.applyTemplate`).
/// A missing template leaves the line as it is.
pub(crate) fn apply_item_templates(item: &mut Value, templates: &HashMap<String, Value>) {
    let Some(Value::Array(entries)) = item.get("entries").cloned() else {
        return;
    };
    if !entries
        .iter()
        .any(|e| e.as_str().is_some_and(|s| s.starts_with("{#itemEntry ")))
    {
        return;
    }
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        let template = entry
            .as_str()
            .and_then(|s| s.strip_prefix("{#itemEntry ")?.strip_suffix('}'))
            .and_then(|reference| {
                let mut parts = reference.split('|');
                let name = parts.next()?;
                let source = parts.next().unwrap_or("DMG");
                templates.get(&entry_key(name, source))
            })
            .and_then(|t| t.get("entriesTemplate"))
            .and_then(Value::as_array);
        match template {
            Some(lines) => {
                for line in lines {
                    let mut line = line.clone();
                    fill_item_placeholders(&mut line, item);
                    out.push(line);
                }
            }
            None => out.push(entry),
        }
    }
    if let Some(object) = item.as_object_mut() {
        object.insert("entries".into(), Value::Array(out));
    }
}

fn fill_item_placeholders(line: &mut Value, item: &Value) {
    walk_strings(line, &mut |s| {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(start) = rest.find("{{") {
            let Some(len) = rest[start..].find("}}") else {
                break;
            };
            out.push_str(&rest[..start]);
            let inner = rest[start + 2..start + len].trim();
            // `{{item.resist}}` or `{{getFullImmRes item.resist}}`: both list the values.
            let path = inner.rsplit(' ').next().unwrap_or(inner);
            let value = path
                .strip_prefix("item.")
                .and_then(|p| p.split('.').try_fold(item, |v, k| v.get(k)));
            out.push_str(&value.map(placeholder_text).unwrap_or_default());
            rest = &rest[start + len + 2..];
        }
        out.push_str(rest);
        out
    });
}

/// Text for a filled placeholder: strings as they are, lists joined ("fire and cold").
fn placeholder_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(list) => {
            let parts: Vec<String> = list
                .iter()
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    Value::Object(o) => o
                        .get("special")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| v.to_string()),
                    other => other.to_string(),
                })
                .collect();
            match parts.as_slice() {
                [] => String::new(),
                [one] => one.clone(),
                [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
            }
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Searchable item fields.
pub(crate) fn details(data: &Value) -> ItemDetails {
    let str_of = |key: &str| data.get(key).and_then(Value::as_str).map(str::to_owned);
    let truthy = |key: &str| match data.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Null) | None => false,
        Some(_) => true,
    };
    let item_type = str_of("type").map(|t| t.split('|').next().unwrap_or("").to_owned());
    let key_of = |v: &Value| -> Option<String> {
        match v {
            Value::String(uid) => {
                let mut parts = uid.split('|');
                Some(entry_key(parts.next()?, parts.next().unwrap_or("dmg")))
            }
            Value::Object(_) => Some(entry_key(
                v.get("name")?.as_str()?,
                v.get("source")?.as_str()?,
            )),
            _ => None,
        }
    };
    let armor_types = ["LA", "MA", "HA", "S"];
    ItemDetails {
        weapon: truthy("weapon")
            || data.get("weaponCategory").is_some()
            || matches!(item_type.as_deref(), Some("M" | "R")),
        armor: truthy("armor") || armor_types.contains(&item_type.as_deref().unwrap_or("")),
        item_type,
        rarity: str_of("rarity"),
        value_cp: data.get("value").and_then(Value::as_f64).map(|v| v as i64),
        weight: data.get("weight").and_then(Value::as_f64),
        attunement: truthy("reqAttune"),
        base_item: data.get("baseItem").and_then(key_of),
        generic_variant: data.get("genericVariant").and_then(key_of),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plus_one_weapon() -> Value {
        let mut v = json!({
            "name": "+1 Weapon", "edition": "classic", "type": "GV|DMG",
            "requires": [{"weapon": true}], "excludes": {"net": true},
            "inherits": {"namePrefix": "+1 ", "source": "DMG", "page": 213, "rarity": "uncommon",
                "bonusWeapon": "+1",
                "entries": ["You have a {=bonusWeapon} bonus to attack and damage rolls made with this magic {=baseName/l}."]}
        });
        finish_generic_variant(&mut v);
        v
    }

    fn longsword(edition: &str) -> Value {
        json!({"name": "Longsword", "source": if edition == "one" {"XPHB"} else {"PHB"}, "edition": edition,
            "page": 149, "type": "M", "rarity": "none", "weight": 3, "value": 1500,
            "dmg1": "1d8", "dmgType": "S", "dmg2": "1d10", "weapon": true})
    }

    #[test]
    fn generic_variant_takes_source_and_rarity_from_inherits() {
        let v = plus_one_weapon();
        assert_eq!(v["source"], "DMG");
        assert_eq!(v["rarity"], "uncommon");
        assert_eq!(
            v["entries"][0],
            "You have a +1 bonus to attack and damage rolls made with this magic {=baseName/l}."
        );
    }

    #[test]
    fn builds_a_specific_variant() {
        let items = specific_variants(&[longsword("classic")], &[plus_one_weapon()]);
        assert_eq!(items.len(), 1);
        let item = &items[0];
        assert_eq!(item["name"], "+1 Longsword");
        assert_eq!(item["source"], "DMG");
        assert_eq!(item["page"], 213);
        assert_eq!(item["dmg1"], "1d8", "keeps the base weapon's damage");
        assert_eq!(item["bonusWeapon"], "+1");
        assert!(item.get("value").is_none(), "no mundane price");
        assert_eq!(item["baseItem"], "Longsword|PHB");
        assert_eq!(item["genericVariant"]["name"], "+1 Weapon");
        assert_eq!(
            item["entries"][0],
            "You have a +1 bonus to attack and damage rolls made with this magic longsword."
        );
        let d = details(item);
        assert_eq!(d.base_item.as_deref(), Some("longsword|phb"));
        assert_eq!(d.generic_variant.as_deref(), Some("+1 weapon|dmg"));
        assert!(d.weapon);
    }

    #[test]
    fn editions_pair_up_and_excludes_apply() {
        // A 2014 variant doesn't apply to the 2024 longsword.
        assert!(specific_variants(&[longsword("one")], &[plus_one_weapon()]).is_empty());
        let net = json!({"name": "Net", "source": "PHB", "edition": "classic", "weapon": true, "net": true});
        assert!(specific_variants(&[net], &[plus_one_weapon()]).is_empty());
        let rope = json!({"name": "Rope", "source": "PHB", "edition": "classic"});
        assert!(specific_variants(&[rope], &[plus_one_weapon()]).is_empty());
    }

    #[test]
    fn fills_shared_item_text() {
        let mut templates = HashMap::new();
        templates.insert(
            "ring of resistance|dmg".to_owned(),
            json!({"name": "Ring of Resistance", "source": "DMG",
                "entriesTemplate": ["You have resistance to {{item.resist}} damage while wearing this ring."]}),
        );
        let mut ring = json!({"name": "Ring of Fire Resistance", "source": "DMG", "resist": ["fire"],
            "entries": ["{#itemEntry Ring of Resistance|DMG}", "It glows."]});
        apply_item_templates(&mut ring, &templates);
        assert_eq!(
            ring["entries"],
            json!([
                "You have resistance to fire damage while wearing this ring.",
                "It glows."
            ])
        );
        let mut unknown = json!({"entries": ["{#itemEntry Missing|DMG}"]});
        apply_item_templates(&mut unknown, &templates);
        assert_eq!(unknown["entries"][0], "{#itemEntry Missing|DMG}");
    }

    #[test]
    fn evaluates_value_expressions_and_articles() {
        let base = json!({"value": 1500, "weight": 3});
        let item = Map::new();
        assert_eq!(
            evaluate("[[baseItem.value]] * 4", &base, &item),
            Some(json!(6000))
        );
        assert_eq!(
            evaluate("[[baseItem.value]] + 10000", &base, &item),
            Some(json!(11500))
        );
        let mut text = json!(["{=baseName/a} {=baseName/l}"]);
        let mut props = Map::new();
        props.insert("baseName".into(), json!("Arrow"));
        apply_properties(&mut text, &props);
        assert_eq!(text[0], "an arrow");
    }
}
