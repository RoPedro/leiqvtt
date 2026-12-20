//! `_copy` inheritance: an entry says "start from entry X of source Y, then apply these
//! modifications". A port of 5etools' `DataUtil.generic.copyApplier` (MIT, 5etools
//! contributors), limited to the modes its data uses; unknown modes fail that entry.

use std::collections::HashMap;

use regex::{Regex, RegexBuilder};
use serde_json::{Map, Value};

use super::json::{as_array, get, get_mut, remove, set, truthy, walk_strings};
use super::variables;
use crate::entry_key;
use crate::tags::split_by_tags;

/// Properties that are *not* inherited unless the copy lists them in `_preserve`.
const PRESERVE_BASE: &[&str] = &[
    "page",
    "otherSources",
    "referenceSources",
    "srd",
    "srd52",
    "basicRules",
    "basicRules2024",
    "reprintedAs",
    "hasFluff",
    "hasFluffImages",
    "hasToken",
    "tokenCredit",
    "tokenCustom",
    "foundryTokenScale",
    "altArt",
    "_versions",
];

/// Extra non-inherited properties for monsters (`DataUtil.monster._MERGE_REQUIRES_PRESERVE`).
pub(crate) const PRESERVE_MONSTER: &[&str] = &[
    "legendaryGroup",
    "environment",
    "soundClip",
    "altArt",
    "variant",
    "dragonCastingColor",
    "familiar",
];

/// Properties that the `*` modification target applies to.
const COPY_ENTRY_PROPS: &[&str] = &[
    "action",
    "bonus",
    "reaction",
    "trait",
    "legendary",
    "mythic",
    "variant",
    "spellcasting",
    "actionHeader",
    "bonusHeader",
    "reactionHeader",
    "legendaryHeader",
    "mythicHeader",
];

type Failure = String;

/// How a `_copy` finds its parent: the same key built from the entry and from the
/// `_copy` object (which carries the same identifying fields).
pub(crate) type KeyFn = fn(&Value) -> Option<String>;

/// The usual identity: name + source, case-insensitive.
pub(crate) fn name_source_key(value: &Value) -> Option<String> {
    Some(entry_key(
        str_field(value, "name")?,
        str_field(value, "source")?,
    ))
}

/// Resolves `_copy` for every entry of one kind. Entries are looked up by their key
/// (name + source unless told otherwise). `templates` are monster templates
/// (`_copy._templates`).
pub(crate) struct Resolver<'a> {
    raws: &'a [Value],
    key: KeyFn,
    by_key: HashMap<String, usize>,
    templates: &'a [Value],
    preserve_extra: &'a [&'a str],
    done: Vec<Option<Result<Value, Failure>>>,
    in_progress: Vec<bool>,
}

impl<'a> Resolver<'a> {
    pub(crate) fn new(
        raws: &'a [Value],
        templates: &'a [Value],
        preserve_extra: &'a [&'a str],
    ) -> Self {
        Self::with_key(raws, templates, preserve_extra, name_source_key)
    }

    pub(crate) fn with_key(
        raws: &'a [Value],
        templates: &'a [Value],
        preserve_extra: &'a [&'a str],
        key: KeyFn,
    ) -> Self {
        let mut by_key = HashMap::with_capacity(raws.len());
        for (index, raw) in raws.iter().enumerate() {
            if let Some(k) = key(raw) {
                by_key.entry(k).or_insert(index);
            }
        }
        Self {
            raws,
            key,
            by_key,
            templates,
            preserve_extra,
            done: vec![None; raws.len()],
            in_progress: vec![false; raws.len()],
        }
    }

    /// The resolved entry at `index`, or why it couldn't be built.
    pub(crate) fn resolve(&mut self, index: usize) -> Result<Value, Failure> {
        if let Some(done) = &self.done[index] {
            return done.clone();
        }
        if self.in_progress[index] {
            return Err("circular _copy".to_owned());
        }
        self.in_progress[index] = true;
        let result = self.build(index);
        self.in_progress[index] = false;
        self.done[index] = Some(result.clone());
        result
    }

    fn build(&mut self, index: usize) -> Result<Value, Failure> {
        let raw = &self.raws[index];
        let Some(copy) = raw.get("_copy") else {
            return Ok(raw.clone());
        };
        // Item types copy by abbreviation; everything else by name.
        let name = str_field(copy, "name")
            .or_else(|| str_field(copy, "abbreviation"))
            .unwrap_or("?");
        let source = str_field(copy, "source").unwrap_or("?");
        let parent = (self.key)(copy).and_then(|k| self.by_key.get(&k).copied());
        let Some(parent) = parent else {
            return Err(format!("_copy target \"{name}\" ({source}) not found"));
        };
        let base = self
            .resolve(parent)
            .map_err(|why| format!("_copy target \"{name}\" ({source}) failed: {why}"))?;
        apply_copy(base, raw.clone(), self.templates, self.preserve_extra)
    }
}

fn str_field<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value.get(key).and_then(Value::as_str)
}

/// `getCopy`: builds `copy_to` from `copy_from` plus `copy_to._copy`'s modifications.
pub(crate) fn apply_copy(
    copy_from: Value,
    mut copy_to: Value,
    templates: &[Value],
    preserve_extra: &[&str],
) -> Result<Value, Failure> {
    let mut meta = copy_to
        .get("_copy")
        .cloned()
        .unwrap_or(Value::Object(Map::new()));
    let mut mods: Vec<(String, Vec<Value>)> = meta
        .get("_mod")
        .and_then(Value::as_object)
        .map(|object| {
            object
                .iter()
                .map(|(k, v)| (k.clone(), as_array(Some(v))))
                .collect()
        })
        .unwrap_or_default();

    // Templates add their own modifications, and root properties applied after the base copy.
    let mut template_roots = Vec::new();
    if let Some(wanted) = meta.get("_templates").and_then(Value::as_array).cloned() {
        let mut applied = Vec::new();
        for want in &wanted {
            let (name, source) = (
                str_field(want, "name").unwrap_or(""),
                str_field(want, "source").unwrap_or(""),
            );
            let template = templates
                .iter()
                .find(|t| {
                    str_field(t, "name").is_some_and(|n| n.trim().eq_ignore_ascii_case(name.trim()))
                        && str_field(t, "source")
                            .is_some_and(|s| s.trim().eq_ignore_ascii_case(source.trim()))
                })
                .ok_or_else(|| format!("template \"{name}\" ({source}) not found"))?;
            if let Some(template_mods) =
                get(template, &["apply", "_mod"]).and_then(Value::as_object)
            {
                for (prop, infos) in template_mods {
                    let infos = as_array(Some(infos));
                    match mods.iter_mut().find(|(p, _)| p == prop) {
                        Some((_, existing)) => existing.extend(infos),
                        None => mods.push((prop.clone(), infos)),
                    }
                }
            }
            if let Some(root) = get(template, &["apply", "_root"]).and_then(Value::as_object) {
                template_roots.push(root.clone());
            }
            applied.push(serde_json::json!({ "name": name, "source": source }));
        }
        if let Some(object) = copy_to.as_object_mut() {
            object.insert("_copy_templates".to_owned(), Value::Array(applied));
        }
        if let Some(object) = meta.as_object_mut() {
            object.shift_remove("_templates");
        }
    }

    let preserve = meta.get("_preserve").cloned().unwrap_or(Value::Null);
    let Some(target) = copy_to.as_object_mut() else {
        return Err("entry is not an object".to_owned());
    };
    let own_root_props: Vec<String> = target.keys().cloned().collect();

    // Inherit every property the copy doesn't set itself (null in the copy deletes it).
    if let Value::Object(from) = copy_from {
        for (key, value) in from {
            match target.get(&key) {
                Some(Value::Null) => {
                    target.shift_remove(&key);
                }
                Some(_) => {}
                None => {
                    let needs_preserve = PRESERVE_BASE.contains(&key.as_str())
                        || preserve_extra.contains(&key.as_str());
                    if !needs_preserve || truthy(preserve.get("*")) || truthy(preserve.get(&key)) {
                        target.insert(key, value);
                    }
                }
            }
        }
    }
    for root in template_roots {
        for (key, value) in root {
            if !own_root_props.contains(&key) {
                target.insert(key, value);
            }
        }
    }

    // Resolve <$variables$> against the entry as built so far, then apply modifications:
    // named properties first, then "_" (whole-entry modes), then "*" (all entry lists).
    for (_, infos) in &mut mods {
        for info in infos.iter_mut() {
            variables::resolve(info, &copy_to);
        }
    }
    let rank = |prop: &str| match prop {
        "_" => 1,
        "*" => 2,
        _ => 0,
    };
    mods.sort_by_key(|(prop, _)| rank(prop));
    for (prop, infos) in &mods {
        match prop.as_str() {
            "*" => {
                for entry_prop in COPY_ENTRY_PROPS {
                    apply_mods(&mut copy_to, infos, Some(entry_prop))?;
                }
            }
            "_" => apply_mods(&mut copy_to, infos, None)?,
            other => apply_mods(&mut copy_to, infos, Some(other))?,
        }
    }

    if let Some(object) = copy_to.as_object_mut() {
        object.insert("_isCopy".to_owned(), Value::Bool(true));
        object.shift_remove("_copy");
    }
    Ok(copy_to)
}

fn apply_mods(entity: &mut Value, infos: &[Value], prop: Option<&str>) -> Result<(), Failure> {
    let path: Vec<&str> = prop.map(|p| p.split('.').collect()).unwrap_or_default();
    let where_ = prop.unwrap_or("_");
    for info in infos {
        if let Some(mode) = info.as_str() {
            match mode {
                "remove" => remove(entity, &path),
                other => return Err(format!("unsupported _mod mode \"{other}\" on {where_}")),
            }
            continue;
        }
        let mode = str_field(info, "mode").unwrap_or("");
        match mode {
            "replaceTxt" => replace_txt(entity, &path, info)?,
            "prependArr" | "appendArr" => {
                let items = as_array(info.get("items"));
                let existing = get(entity, &path)
                    .filter(|v| !v.is_null())
                    .map(|v| as_array(Some(v)));
                let merged = match existing {
                    Some(existing) if mode == "prependArr" => {
                        items.into_iter().chain(existing).collect()
                    }
                    Some(existing) => existing.into_iter().chain(items).collect(),
                    None => items,
                };
                set(entity, &path, Value::Array(merged));
            }
            "appendIfNotExistsArr" => {
                let items = as_array(info.get("items"));
                let mut existing = as_array(get(entity, &path));
                for item in items {
                    if !existing.contains(&item) {
                        existing.push(item);
                    }
                }
                set(entity, &path, Value::Array(existing));
            }
            "replaceArr" => replace_arr(entity, &path, info, where_)?,
            "insertArr" => {
                let items = as_array(info.get("items"));
                let array = get_mut(entity, &path)
                    .and_then(Value::as_array_mut)
                    .ok_or_else(|| format!("insertArr: no \"{where_}\" array"))?;
                let index = info.get("index").and_then(Value::as_i64).unwrap_or(-1);
                let at = if index < 0 {
                    array.len()
                } else {
                    (index as usize).min(array.len())
                };
                array.splice(at..at, items);
            }
            "removeArr" => remove_arr(entity, &path, info, where_)?,
            "renameArr" => rename_arr(entity, &path, info, where_)?,
            "setProp" => {
                let mut full: Vec<&str> = if path == ["*"] {
                    Vec::new()
                } else {
                    path.clone()
                };
                if let Some(sub) = str_field(info, "prop") {
                    full.extend(sub.split('.'));
                }
                set(
                    entity,
                    &full,
                    info.get("value").cloned().unwrap_or(Value::Null),
                );
            }
            "prefixSuffixStringProp" => {
                let mut full: Vec<&str> = if path == ["*"] {
                    Vec::new()
                } else {
                    path.clone()
                };
                if let Some(sub) = str_field(info, "prop") {
                    full.extend(sub.split('.'));
                }
                if let Some(text) = get(entity, &full).and_then(Value::as_str) {
                    let new = format!(
                        "{}{text}{}",
                        str_field(info, "prefix").unwrap_or(""),
                        str_field(info, "suffix").unwrap_or("")
                    );
                    set(entity, &full, Value::String(new));
                }
            }
            "addSkills" => add_bonuses(entity, info, "skills", "skill", skill_ability),
            "addSaves" => add_bonuses(entity, info, "saves", "save", |save| save),
            "addSenses" => add_senses(entity, info),
            "appendStr" => {
                let addition = str_field(info, "str").unwrap_or("");
                let joined = match get(entity, &path)
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    Some(existing) => format!(
                        "{existing}{}{addition}",
                        str_field(info, "joiner").unwrap_or("")
                    ),
                    None => addition.to_owned(),
                };
                set(entity, &path, Value::String(joined));
            }
            "replaceOrAppendArr" => {
                if get(entity, &path).is_some_and(Value::is_array)
                    && replace_arr(entity, &path, info, where_).is_ok()
                {
                    continue;
                }
                let mut existing = as_array(get(entity, &path));
                existing.extend(as_array(info.get("items")));
                set(entity, &path, Value::Array(existing));
            }
            "scalarAddProp" | "scalarMultProp" => {
                scalar_prop(entity, &path, info, mode == "scalarMultProp")
            }
            "scalarAddHit" => add_to_tag_numbers(entity, &path, info, &HIT_TAG, "hit"),
            "scalarAddDc" => add_to_tag_numbers(entity, &path, info, &DC_TAG, "dc"),
            "maxSize" => max_size(entity, info)?,
            "scalarMultXp" => scalar_mult_xp(entity, info),
            "addSpells" => add_spells(entity, info)?,
            "replaceSpells" => replace_spells(entity, info)?,
            "removeSpells" => remove_spells(entity, info)?,
            other => return Err(format!("unsupported _mod mode \"{other}\" on {where_}")),
        }
    }
    Ok(())
}

/// JS replacement strings use `$1`; the regex crate needs `${1}` (`$1a` is a named group).
fn js_replacement(with: &str) -> String {
    let mut out = String::with_capacity(with.len());
    let mut chars = with.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match chars.peek().copied() {
            Some('$') => {
                chars.next();
                out.push_str("$$");
            }
            Some('&') => {
                chars.next();
                out.push_str("${0}");
            }
            Some(d) if d.is_ascii_digit() => {
                let mut digits = String::new();
                while let Some(d) = chars.peek().copied().filter(char::is_ascii_digit) {
                    digits.push(d);
                    chars.next();
                }
                out.push_str(&format!("${{{digits}}}"));
            }
            _ => out.push_str("$$"),
        }
    }
    out
}

fn build_regex(pattern: &str, flags: &str) -> Result<Regex, Failure> {
    RegexBuilder::new(pattern)
        .case_insensitive(flags.contains('i'))
        .multi_line(flags.contains('m'))
        .dot_matches_new_line(flags.contains('s'))
        .build()
        .map_err(|e| format!("invalid regex \"{pattern}\": {e}"))
}

fn replace_txt(entity: &mut Value, path: &[&str], info: &Value) -> Result<(), Failure> {
    let pattern = str_field(info, "replace").unwrap_or("");
    let re = build_regex(pattern, str_field(info, "flags").unwrap_or(""))?;
    let with = js_replacement(str_field(info, "with").unwrap_or(""));
    let tag_insensitive = info
        .get("tagInsensitive")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut replace = |text: &str| -> String {
        if tag_insensitive {
            return re.replace_all(text, with.as_str()).into_owned();
        }
        split_by_tags(text)
            .into_iter()
            .map(|part| {
                if part.starts_with("{@") {
                    part.to_owned()
                } else {
                    re.replace_all(part, with.as_str()).into_owned()
                }
            })
            .collect()
    };
    let props: Vec<Option<String>> = match info.get("props").and_then(Value::as_array) {
        Some(list) => list.iter().map(|p| p.as_str().map(str::to_owned)).collect(),
        None => vec![
            None,
            Some("entries".into()),
            Some("headerEntries".into()),
            Some("footerEntries".into()),
        ],
    };
    let Some(items) = get_mut(entity, path).and_then(Value::as_array_mut) else {
        return Ok(());
    };
    for item in items.iter_mut() {
        if let Value::String(text) = item {
            if props.contains(&None) {
                *text = replace(text);
            }
            continue;
        }
        for prop in props.iter().flatten() {
            if let Some(value) = item.get_mut(prop.as_str())
                && truthy(Some(value))
            {
                walk_strings(value, &mut replace);
            }
        }
    }
    Ok(())
}

fn replace_arr(
    entity: &mut Value,
    path: &[&str],
    info: &Value,
    where_: &str,
) -> Result<(), Failure> {
    let items = as_array(info.get("items"));
    let array = get_mut(entity, path)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| format!("replaceArr: no \"{where_}\" array"))?;
    let replace = info.get("replace").cloned().unwrap_or(Value::Null);
    let index = if let Some(pattern) = replace.get("regex").and_then(Value::as_str) {
        let re = build_regex(pattern, str_field(&replace, "flags").unwrap_or(""))?;
        array.iter().position(|it| match name_of(it) {
            Some(name) => re.is_match(name),
            None => it.as_str().is_some_and(|s| re.is_match(s)),
        })
    } else if let Some(index) = replace.get("index").and_then(Value::as_u64) {
        Some(index as usize).filter(|i| *i < array.len())
    } else {
        let wanted = replace.as_str().unwrap_or("");
        array.iter().position(|it| match name_of(it) {
            Some(name) => name == wanted,
            None => it.as_str() == Some(wanted),
        })
    };
    let index = index.ok_or_else(|| format!("replaceArr: \"{replace}\" not found in {where_}"))?;
    array.splice(index..=index, items);
    Ok(())
}

/// An item's truthy `name` (`it.name ? … : …` in 5etools).
fn name_of(item: &Value) -> Option<&str> {
    item.get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.is_empty())
}

/// `renameArr`: renames list items, `{"renames": [{"rename": "Old", "with": "New"}]}`.
fn rename_arr(
    entity: &mut Value,
    path: &[&str],
    info: &Value,
    where_: &str,
) -> Result<(), Failure> {
    let array = get_mut(entity, path)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| format!("renameArr: no \"{where_}\" array"))?;
    for rename in as_array(info.get("renames")) {
        let (Some(old), Some(new)) = (rename.get("rename"), rename.get("with")) else {
            return Err(format!("renameArr: bad rename {rename} in {where_}"));
        };
        let item = array
            .iter_mut()
            .find(|it| it.get("name") == Some(old))
            .ok_or_else(|| format!("renameArr: \"{old}\" not found in {where_}"))?;
        if let Some(object) = item.as_object_mut() {
            object.insert("name".into(), new.clone());
        }
    }
    Ok(())
}

fn remove_arr(
    entity: &mut Value,
    path: &[&str],
    info: &Value,
    where_: &str,
) -> Result<(), Failure> {
    let force = info.get("force").and_then(Value::as_bool).unwrap_or(false);
    let array = get_mut(entity, path)
        .and_then(Value::as_array_mut)
        .ok_or_else(|| format!("removeArr: no \"{where_}\" array"))?;
    if info.get("names").is_some() {
        for name in as_array(info.get("names")) {
            match array.iter().position(|it| it.get("name") == Some(&name)) {
                Some(index) => {
                    array.remove(index);
                }
                None if force => {}
                None => return Err(format!("removeArr: \"{name}\" not found in {where_}")),
            }
        }
    } else if info.get("items").is_some() {
        for item in as_array(info.get("items")) {
            let index = array
                .iter()
                .position(|it| it == &item)
                .ok_or_else(|| format!("removeArr: item {item} not found in {where_}"))?;
            array.remove(index);
        }
    } else {
        return Err("removeArr needs \"names\" or \"items\"".to_owned());
    }
    Ok(())
}

fn skill_ability(skill: &str) -> &'static str {
    match skill {
        "athletics" => "str",
        "acrobatics" | "sleight of hand" | "stealth" => "dex",
        "arcana" | "history" | "investigation" | "nature" | "religion" => "int",
        "animal handling" | "insight" | "medicine" | "perception" | "survival" => "wis",
        _ => "cha", // deception, intimidation, performance, persuasion
    }
}

/// `addSkills` / `addSaves`: proficiency (1) or expertise (2) in each listed skill or
/// save, never lowering an existing bonus.
fn add_bonuses(
    entity: &mut Value,
    info: &Value,
    list: &str,
    prop: &str,
    ability_of: fn(&str) -> &str,
) {
    let pb = variables::cr_to_pb(entity).unwrap_or(0);
    let Some(wanted) = info.get(list).and_then(Value::as_object) else {
        return;
    };
    let mut updates = Vec::new();
    for (name, multiplier) in wanted {
        let multiplier = multiplier.as_i64().unwrap_or(1);
        let ability = variables::ability_mod(entity, ability_of(name)).unwrap_or(0);
        let total = multiplier * pb + ability;
        let current = get(entity, &[prop, name.as_str()]).and_then(|v| match v {
            Value::String(s) => s.trim().trim_start_matches('+').parse::<i64>().ok(),
            Value::Number(n) => n.as_i64(),
            _ => None,
        });
        if current.is_none_or(|current| current < total) {
            let value = if total >= 0 {
                Value::String(format!("+{total}"))
            } else {
                Value::from(total)
            };
            updates.push((name.clone(), value));
        }
    }
    for (name, value) in updates {
        set(entity, &[prop, name.as_str()], value);
    }
}

/// `addSenses`: adds "darkvision 60 ft." style senses, keeping a longer existing range.
fn add_senses(entity: &mut Value, info: &Value) {
    let mut senses = as_array(entity.get("senses"));
    for sense in as_array(info.get("senses")) {
        let kind = str_field(&sense, "type").unwrap_or("");
        let range = sense.get("range").and_then(Value::as_i64).unwrap_or(0);
        let Ok(re) = Regex::new(&format!("(?i){} (\\d+)", regex::escape(kind))) else {
            continue;
        };
        let text = format!("{kind} {range} ft.");
        let found = senses
            .iter()
            .position(|s| s.as_str().is_some_and(|s| re.is_match(s)));
        match found {
            Some(index) => {
                let current = senses[index]
                    .as_str()
                    .and_then(|s| re.captures(s))
                    .and_then(|caps| caps.get(1))
                    .and_then(|m| m.as_str().parse::<i64>().ok())
                    .unwrap_or(0);
                if current < range {
                    senses[index] = Value::String(text);
                }
            }
            None => senses.push(Value::String(text)),
        }
    }
    if let Some(object) = entity.as_object_mut() {
        object.insert("senses".to_owned(), Value::Array(senses));
    }
}

/// `scalarAddProp` / `scalarMultProp` on one property (or every property with `*`) of an
/// object, keeping "+N" strings as strings.
fn scalar_prop(entity: &mut Value, path: &[&str], info: &Value, multiply: bool) {
    let scalar = info
        .get("scalar")
        .and_then(Value::as_f64)
        .unwrap_or(if multiply { 1.0 } else { 0.0 });
    let floor = info.get("floor").and_then(Value::as_bool).unwrap_or(false);
    let Some(target) = get_mut(entity, path).and_then(Value::as_object_mut) else {
        return;
    };
    let keys: Vec<String> = match str_field(info, "prop") {
        Some("*") => target.keys().cloned().collect(),
        Some(prop) => vec![prop.to_owned()],
        None => Vec::new(),
    };
    for key in keys {
        let Some(value) = target.get(&key) else {
            continue;
        };
        let number = match value {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.trim().trim_start_matches('+').parse::<f64>().ok(),
            _ => None,
        };
        let Some(number) = number else {
            continue;
        };
        let mut out = if multiply {
            number * scalar
        } else {
            number + scalar
        };
        if multiply && floor {
            out = out.floor();
        }
        let new = if value.is_string() {
            Value::String(format!(
                "{}{}",
                if out >= 0.0 { "+" } else { "" },
                js_number(out)
            ))
        } else if out.fract() == 0.0 {
            Value::from(out as i64)
        } else {
            Value::from(out)
        };
        target.insert(key, new);
    }
}

fn js_number(n: f64) -> String {
    if n.fract() == 0.0 {
        (n as i64).to_string()
    } else {
        n.to_string()
    }
}

static HIT_TAG: std::sync::LazyLock<Option<Regex>> =
    std::sync::LazyLock::new(|| Regex::new(r"\{@hit ([-+]?\d+)\}").ok());
static DC_TAG: std::sync::LazyLock<Option<Regex>> =
    std::sync::LazyLock::new(|| Regex::new(r"\{@dc (\d+)(?:\|[^}]+)?\}").ok());

/// `scalarAddHit` / `scalarAddDc`: adds to every `{@hit N}` / `{@dc N}` under the path.
fn add_to_tag_numbers(
    entity: &mut Value,
    path: &[&str],
    info: &Value,
    tag: &Option<Regex>,
    name: &str,
) {
    let scalar = info.get("scalar").and_then(Value::as_i64).unwrap_or(0);
    let (Some(re), Some(target)) = (tag.as_ref(), get_mut(entity, path)) else {
        return;
    };
    walk_strings(target, &mut |text| {
        re.replace_all(text, |caps: &regex::Captures<'_>| {
            let n: i64 = caps
                .get(1)
                .and_then(|m| m.as_str().parse().ok())
                .unwrap_or(0);
            format!("{{@{name} {}}}", n + scalar)
        })
        .into_owned()
    });
}

const SIZES: &[&str] = &["F", "D", "T", "S", "M", "L", "H", "G", "C", "V"];

/// `maxSize`: drops sizes above the maximum (or uses the maximum if none remain).
fn max_size(entity: &mut Value, info: &Value) -> Result<(), Failure> {
    let max = str_field(info, "max")
        .and_then(|m| SIZES.iter().position(|s| *s == m))
        .ok_or("maxSize: unknown size")?;
    let current: Vec<usize> = as_array(entity.get("size"))
        .iter()
        .map(|s| {
            s.as_str()
                .and_then(|s| SIZES.iter().position(|x| *x == s))
                .ok_or("maxSize: unknown size")
        })
        .collect::<Result<_, _>>()?;
    let mut next: Vec<usize> = current.into_iter().filter(|ix| *ix <= max).collect();
    next.sort_unstable();
    if next.is_empty() {
        next.push(max);
    }
    set(
        entity,
        &["size"],
        Value::Array(next.into_iter().map(|ix| Value::from(SIZES[ix])).collect()),
    );
    Ok(())
}

/// XP by challenge rating (`Parser.crToXpNumber`).
fn cr_to_xp(cr: f64) -> Option<f64> {
    const TABLE: &[(f64, f64)] = &[
        (0.0, 10.0),
        (0.125, 25.0),
        (0.25, 50.0),
        (0.5, 100.0),
        (1.0, 200.0),
        (2.0, 450.0),
        (3.0, 700.0),
        (4.0, 1100.0),
        (5.0, 1800.0),
        (6.0, 2300.0),
        (7.0, 2900.0),
        (8.0, 3900.0),
        (9.0, 5000.0),
        (10.0, 5900.0),
        (11.0, 7200.0),
        (12.0, 8400.0),
        (13.0, 10000.0),
        (14.0, 11500.0),
        (15.0, 13000.0),
        (16.0, 15000.0),
        (17.0, 18000.0),
        (18.0, 20000.0),
        (19.0, 22000.0),
        (20.0, 25000.0),
        (21.0, 33000.0),
        (22.0, 41000.0),
        (23.0, 50000.0),
        (24.0, 62000.0),
        (25.0, 75000.0),
        (26.0, 90000.0),
        (27.0, 105000.0),
        (28.0, 120000.0),
        (29.0, 135000.0),
        (30.0, 155000.0),
    ];
    TABLE
        .iter()
        .find(|(c, _)| (*c - cr).abs() < 1e-9)
        .map(|(_, xp)| *xp)
}

/// `scalarMultXp`: multiplies the creature's XP, turning `cr` into `{cr, xp}` if needed.
fn scalar_mult_xp(entity: &mut Value, info: &Value) {
    let scalar = info.get("scalar").and_then(Value::as_f64).unwrap_or(1.0);
    let floor = info.get("floor").and_then(Value::as_bool).unwrap_or(false);
    let output = |xp: f64| {
        let out = xp * scalar;
        let out = if floor { out.floor() } else { out };
        if out.fract() == 0.0 {
            Value::from(out as i64)
        } else {
            Value::from(out)
        }
    };
    let Some(cr) = entity.get("cr").cloned() else {
        return;
    };
    if let Some(xp) = cr.get("xp").and_then(Value::as_f64) {
        set(entity, &["cr", "xp"], output(xp));
        return;
    }
    let Some(xp) = variables::cr_number(Some(&cr)).and_then(cr_to_xp) else {
        return;
    };
    let mut object = match cr {
        Value::Object(object) => object,
        other => Map::from_iter([("cr".to_owned(), other)]),
    };
    object.insert("xp".to_owned(), output(xp));
    set(entity, &["cr"], Value::Object(object));
}

const SPELL_USE_PROPS: &[&str] = &[
    "recharge",
    "legendary",
    "charges",
    "rest",
    "restLong",
    "daily",
    "weekly",
    "monthly",
    "yearly",
];

fn sort_lower(items: &mut [Value]) {
    items.sort_by_key(|v| v.as_str().unwrap_or("").to_lowercase());
}

fn spellcasting<'v>(entity: &'v mut Value, name: Option<&str>) -> Result<&'v mut Value, Failure> {
    let list = entity
        .get_mut("spellcasting")
        .and_then(Value::as_array_mut)
        .ok_or("creature has no spellcasting")?;
    match name {
        Some(name) => list
            .iter_mut()
            .find(|sc| sc.get("name").and_then(Value::as_str) == Some(name))
            .ok_or_else(|| format!("no spellcasting trait named \"{name}\"")),
        None => list
            .first_mut()
            .ok_or_else(|| "creature has no spellcasting".to_owned()),
    }
}

fn add_spells(entity: &mut Value, info: &Value) -> Result<(), Failure> {
    let caster = spellcasting(entity, str_field(info, "name"))?;
    let Some(caster) = caster.as_object_mut() else {
        return Ok(());
    };
    if let Some(new_levels) = info.get("spells").and_then(Value::as_object) {
        let spells = caster
            .entry("spells")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(spells) = spells.as_object_mut() {
            for (level, new) in new_levels {
                match spells.get_mut(level).and_then(Value::as_object_mut) {
                    None => {
                        spells.insert(level.clone(), new.clone());
                    }
                    Some(old) => {
                        for (key, value) in new.as_object().into_iter().flatten() {
                            match old.get_mut(key) {
                                Some(Value::Array(existing)) => {
                                    existing.extend(as_array(Some(value)));
                                    sort_lower(existing);
                                }
                                Some(Value::Object(_)) => {
                                    return Err(format!("spells.{level}.{key} is not an array"));
                                }
                                _ => {
                                    old.insert(key.clone(), value.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for prop in ["constant", "will", "ritual"] {
        if let Some(new) = info.get(prop).and_then(Value::as_array) {
            let list = caster
                .entry(prop)
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Some(list) = list.as_array_mut() {
                list.extend(new.iter().cloned());
            }
        }
    }
    for prop in SPELL_USE_PROPS {
        if let Some(new) = info.get(*prop).and_then(Value::as_object) {
            let uses = caster
                .entry(*prop)
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(uses) = uses.as_object_mut() {
                for (key, spells) in new {
                    let list = uses
                        .entry(key.clone())
                        .or_insert_with(|| Value::Array(Vec::new()));
                    if let Some(list) = list.as_array_mut() {
                        list.extend(as_array(Some(spells)));
                    }
                }
            }
        }
    }
    Ok(())
}

fn replace_in(list: &mut Vec<Value>, replace_meta: &Value) -> Result<(), Failure> {
    let target = replace_meta.get("replace").cloned().unwrap_or(Value::Null);
    let with = as_array(replace_meta.get("with"));
    let index = list
        .iter()
        .position(|it| it == &target)
        .ok_or_else(|| format!("spell {target} to replace not found"))?;
    list.splice(index..=index, with);
    sort_lower(list);
    Ok(())
}

fn replace_spells(entity: &mut Value, info: &Value) -> Result<(), Failure> {
    let caster = spellcasting(entity, None)?;
    if let Some(levels) = info.get("spells").and_then(Value::as_object) {
        for (level, metas) in levels {
            if let Some(list) =
                get_mut(caster, &["spells", level.as_str(), "spells"]).and_then(Value::as_array_mut)
            {
                for meta in as_array(Some(metas)) {
                    replace_in(list, &meta)?;
                }
            }
        }
    }
    if let Some(daily) = info.get("daily").and_then(Value::as_object) {
        for (key, metas) in daily {
            let list = get_mut(caster, &["daily", key.as_str()])
                .and_then(Value::as_array_mut)
                .ok_or_else(|| format!("no daily \"{key}\" spells"))?;
            for meta in as_array(Some(metas)) {
                replace_in(list, &meta)?;
            }
        }
    }
    Ok(())
}

fn remove_spells(entity: &mut Value, info: &Value) -> Result<(), Failure> {
    let caster = spellcasting(entity, None)?;
    if let Some(levels) = info.get("spells").and_then(Value::as_object) {
        for (level, removed) in levels {
            let removed = as_array(Some(removed));
            if let Some(list) =
                get_mut(caster, &["spells", level.as_str(), "spells"]).and_then(Value::as_array_mut)
            {
                list.retain(|spell| !removed.contains(spell));
            }
        }
    }
    // 5etools computes this filter but never stores it (a no-op there); we apply it.
    for prop in ["constant", "will", "ritual"] {
        let removed = as_array(info.get(prop));
        if let Some(list) = caster.get_mut(prop).and_then(Value::as_array_mut) {
            list.retain(|spell| !removed.contains(spell));
        }
    }
    for prop in SPELL_USE_PROPS {
        if let Some(uses) = info.get(*prop).and_then(Value::as_object) {
            for (key, removed) in uses {
                let removed = as_array(Some(removed));
                if let Some(list) =
                    get_mut(caster, &[prop, key.as_str()]).and_then(Value::as_array_mut)
                {
                    list.retain(|spell| !removed.contains(spell));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> Value {
        json!({
            "name": "Test Brute", "source": "TST", "page": 12, "srd": true,
            "size": ["M"], "str": 16, "cr": "2",
            "environment": ["hill"],
            "action": [
                {"name": "Club", "entries": ["The brute swings. {@hit 5} to hit."]},
                {"name": "Rock", "entries": ["It throws a rock."]}
            ],
            "trait": [{"name": "Tough", "entries": ["The brute is tough."]}]
        })
    }

    fn copy(of: Value) -> Result<Value, Failure> {
        apply_copy(base(), of, &[], PRESERVE_MONSTER)
    }

    #[test]
    fn renames_list_items() {
        let mut monster = json!({"trait": [{"name": "Old Trait", "entries": ["x"]}]});
        rename_arr(
            &mut monster,
            &["trait"],
            &json!({"renames": {"rename": "Old Trait", "with": "New Trait"}}),
            "trait",
        )
        .unwrap();
        assert_eq!(monster["trait"][0]["name"], "New Trait");
        assert!(
            rename_arr(
                &mut monster,
                &["trait"],
                &json!({"renames": [{"rename": "Missing", "with": "X"}]}),
                "trait"
            )
            .is_err()
        );
    }

    #[test]
    fn inherits_except_preserve_only_properties() {
        let out = copy(json!({"name": "Brute Chief", "source": "TS2", "_copy": {"name": "Test Brute", "source": "TST"}})).unwrap();
        assert_eq!(out["name"], "Brute Chief");
        assert_eq!(out["str"], 16);
        assert!(out.get("page").is_none(), "page needs _preserve");
        assert!(out.get("srd").is_none());
        assert!(
            out.get("environment").is_none(),
            "monster-specific preserve"
        );
        assert_eq!(out["_isCopy"], true);
        assert!(out.get("_copy").is_none());

        let kept = copy(json!({"name": "B", "source": "T", "_copy": {"name": "x", "source": "y", "_preserve": {"page": true}}})).unwrap();
        assert_eq!(kept["page"], 12);
        let all = copy(json!({"name": "B", "source": "T", "_copy": {"name": "x", "source": "y", "_preserve": {"*": true}}})).unwrap();
        assert_eq!(all["environment"], json!(["hill"]));
    }

    #[test]
    fn null_in_copy_deletes_the_property() {
        let out = copy(json!({"name": "B", "source": "T", "trait": null, "_copy": {"name": "x", "source": "y"}})).unwrap();
        assert!(out.get("trait").is_none());
    }

    #[test]
    fn array_modes() {
        let out = copy(json!({"name": "B", "source": "T", "_copy": {"name": "x", "source": "y", "_mod": {
            "action": [
                {"mode": "replaceArr", "replace": "Club", "items": {"name": "Maul", "entries": ["Bonk."]}},
                {"mode": "appendArr", "items": {"name": "Shove", "entries": ["Push."]}},
                {"mode": "insertArr", "index": 0, "items": [{"name": "Multiattack", "entries": ["Two attacks."]}]},
                {"mode": "removeArr", "names": "Rock"}
            ],
            "trait": {"mode": "prependArr", "items": {"name": "Brave", "entries": ["Fearless."]}}
        }}})).unwrap();
        let names: Vec<&str> = out["action"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Multiattack", "Maul", "Shove"]);
        assert_eq!(out["trait"][0]["name"], "Brave");
        assert_eq!(out["trait"][1]["name"], "Tough");
    }

    #[test]
    fn replace_txt_skips_tags_and_converts_groups() {
        let out = copy(json!({"name": "B", "source": "T", "_copy": {"name": "x", "source": "y", "_mod": {
            "*": {"mode": "replaceTxt", "replace": "(the )brute", "with": "$1ogre", "flags": "i"},
            "trait": {"mode": "replaceTxt", "replace": "hit", "with": "HIT"}
        }}})).unwrap();
        assert_eq!(
            out["action"][0]["entries"][0],
            "The ogre swings. {@hit 5} to hit."
        );
        assert_eq!(out["trait"][0]["entries"][0], "The ogre is tough.");
    }

    #[test]
    fn set_prop_remove_and_variables() {
        let out = copy(json!({"name": "Big Brute", "source": "T", "_copy": {"name": "x", "source": "y", "_mod": {
            "_": {"mode": "setProp", "prop": "speed.fly", "value": 30},
            "trait": "remove",
            "action": {"mode": "appendArr", "items": {"name": "Slam", "entries": ["<$title_short_name$> attacks: {@hit <$to_hit__str$>}."]}}
        }}})).unwrap();
        assert_eq!(out["speed"]["fly"], 30);
        assert!(out.get("trait").is_none());
        assert_eq!(
            out["action"][2]["entries"][0],
            "The big brute attacks: {@hit +5}."
        );
    }

    #[test]
    fn add_skills_never_lowers() {
        let out = copy(json!({"name": "B", "source": "T", "skill": {"athletics": "+9"}, "_copy": {"name": "x", "source": "y", "_mod": {
            "_": {"mode": "addSkills", "skills": {"athletics": 1, "intimidation": 2}}
        }}})).unwrap();
        assert_eq!(out["skill"]["athletics"], "+9");
        assert_eq!(out["skill"]["intimidation"], "+4"); // 2 × PB 2 + CHA (missing → 0)
    }

    #[test]
    fn template_modes() {
        let out = copy(json!({"name": "B", "source": "T", "size": ["L", "H"], "hp": {"average": 33, "formula": "6d10"},
            "senses": ["blindsight 10 ft.", "darkvision 30 ft."], "save": {"str": "+1"},
            "_copy": {"name": "x", "source": "y", "_mod": {
                "_": [
                    {"mode": "addSenses", "senses": [{"type": "darkvision", "range": 60}, {"type": "truesight", "range": 5}]},
                    {"mode": "addSaves", "saves": {"str": 1}},
                    {"mode": "maxSize", "max": "L"},
                    {"mode": "scalarMultXp", "scalar": 0.5, "floor": true}
                ],
                "hp": [
                    {"mode": "scalarMultProp", "prop": "average", "scalar": 0.5, "floor": true},
                    {"mode": "prefixSuffixStringProp", "prop": "formula", "prefix": "(", "suffix": ") / 2"}
                ],
                "action": [{"mode": "scalarAddHit", "scalar": -2}, {"mode": "scalarAddDc", "scalar": 1}]
            }}}))
        .unwrap();
        assert_eq!(
            out["senses"],
            json!(["blindsight 10 ft.", "darkvision 60 ft.", "truesight 5 ft."])
        );
        assert_eq!(out["save"]["str"], "+5"); // PB 2 + STR 16 (+3)
        assert_eq!(out["size"], json!(["L"]));
        assert_eq!(out["cr"], json!({"cr": "2", "xp": 225}));
        assert_eq!(out["hp"], json!({"average": 16, "formula": "(6d10) / 2"}));
        assert_eq!(
            out["action"][0]["entries"][0],
            "The brute swings. {@hit 3} to hit."
        );
    }

    #[test]
    fn unknown_mode_fails_the_entry() {
        let err = copy(json!({"name": "B", "source": "T", "_copy": {"name": "x", "source": "y", "_mod": {"_": {"mode": "teleport"}}}})).unwrap_err();
        assert!(err.contains("teleport"));
    }

    #[test]
    fn templates_add_mods_and_root_properties() {
        let templates = vec![json!({"name": "Hill Kin", "source": "TST", "apply": {
            "_root": {"languages": ["Giant"], "str": 1},
            "_mod": {"trait": {"mode": "appendArr", "items": {"name": "Kin", "entries": ["Kin."]}}}
        }})];
        let out = apply_copy(base(), json!({"name": "B", "source": "T", "_copy": {"name": "x", "source": "y", "_templates": [{"name": "hill kin", "source": "tst"}]}}), &templates, PRESERVE_MONSTER).unwrap();
        assert_eq!(out["languages"], json!(["Giant"]));
        assert_eq!(out["str"], 1, "template root overrides inherited values");
        assert_eq!(out["trait"][1]["name"], "Kin");
        assert_eq!(
            out["_copy_templates"],
            json!([{"name": "hill kin", "source": "tst"}])
        );
    }

    #[test]
    fn resolver_follows_chains_and_detects_cycles() {
        let raws = vec![
            base(),
            json!({"name": "Mid", "source": "TS2", "_copy": {"name": "test brute", "source": "tst"}}),
            json!({"name": "Top", "source": "TS3", "_copy": {"name": "Mid", "source": "TS2"}}),
            json!({"name": "Loop A", "source": "L", "_copy": {"name": "Loop B", "source": "L"}}),
            json!({"name": "Loop B", "source": "L", "_copy": {"name": "Loop A", "source": "L"}}),
            json!({"name": "Orphan", "source": "L", "_copy": {"name": "Nobody", "source": "L"}}),
        ];
        let mut resolver = Resolver::new(&raws, &[], PRESERVE_MONSTER);
        assert_eq!(resolver.resolve(2).unwrap()["str"], 16);
        assert!(resolver.resolve(3).unwrap_err().contains("circular"));
        assert!(resolver.resolve(5).unwrap_err().contains("not found"));
    }

    #[test]
    fn js_replacement_strings() {
        assert_eq!(js_replacement("$1horned"), "${1}horned");
        assert_eq!(js_replacement("a$&b$$c"), "a${0}b$$c");
    }
}
