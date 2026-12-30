//! Converts a resolved 5etools monster (as stored in the compendium, `_copy` already
//! applied) into a [`Creature`].
//!
//! Anything that can't be read is kept as text where the model allows it, and reported
//! as a warning; only a missing name is an error.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use leiqvtt_compendium::{Token, entry_key, strip_tags, tokenize};
use regex::Regex;
use serde_json::{Map, Value};

use crate::core::{Ability, AbilityScores, ChallengeRating, Condition, DamageType, Size, Skill};
use crate::creature::{
    ArmorClass, Challenge, ConditionDefense, Creature, CreatureType, DamageDefense, Declared,
    Feature, Gear, HitPoints, Initiative, LegendaryActions, Origin, Section, Sense, SenseKind,
    Speed, SpeedValue, SpellFrequency, SpellGroup, SpellRef, Spellcasting,
};
use crate::rollable::{cost_from_name, extract, uses_from_name};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    #[error("the entry is not an object")]
    NotAnObject,
    #[error("the entry has no name")]
    NoName,
}

/// A converted creature and what couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Conversion {
    pub creature: Creature,
    pub warnings: Vec<String>,
}

/// Converts one monster entry.
pub fn monster(entry: &Value) -> Result<Conversion, ConvertError> {
    let m = entry.as_object().ok_or(ConvertError::NotAnObject)?;
    let name = m
        .get("name")
        .and_then(Value::as_str)
        .ok_or(ConvertError::NoName)?
        .to_owned();
    let mut w = Warnings(Vec::new());

    let origin = m
        .get("source")
        .and_then(Value::as_str)
        .map(|source| Origin {
            key: entry_key(&name, source),
            source: source.to_owned(),
            page: m
                .get("page")
                .and_then(Value::as_u64)
                .and_then(|p| u32::try_from(p).ok()),
        });

    let size = strings(m.get("size"))
        .iter()
        .filter_map(|code| Size::from_code(code).or_else(|| w.add(format!("size {code}"))))
        .collect();

    let (alignment, alignment_note) = alignment(m.get("alignment"));
    let creature = Creature {
        origin,
        size,
        creature_type: creature_type(m.get("type")),
        alignment,
        alignment_note,
        armor_class: armor_class(m.get("ac"), &mut w),
        hit_points: hit_points(m.get("hp"), &mut w),
        hit_point_state: Default::default(),
        death_saves: Default::default(),
        speed: speed(m.get("speed"), &mut w),
        initiative: initiative(m.get("initiative")),
        abilities: abilities(m, &mut w),
        saves: declared_map(m.get("save"), Ability::parse, &mut w, "save"),
        skills: declared_map(m.get("skill"), Skill::parse, &mut w, "skill"),
        skill_notes: skill_notes(m.get("skill")),
        senses: strings(m.get("senses")).iter().map(|s| sense(s)).collect(),
        passive_perception: m.get("passive").and_then(as_i32),
        resistances: damage_defenses(m.get("resist"), "resist", &mut w),
        immunities: damage_defenses(m.get("immune"), "immune", &mut w),
        vulnerabilities: damage_defenses(m.get("vulnerable"), "vulnerable", &mut w),
        condition_immunities: condition_defenses(m.get("conditionImmune"), &mut w),
        languages: strings(m.get("languages")),
        gear: gear(m.get("gear")),
        challenge: challenge(m.get("cr")),
        proficiency_bonus: None,
        level: None,
        save_proficiencies: BTreeMap::new(),
        skill_proficiencies: BTreeMap::new(),
        features: features(m),
        legendary: m.get("legendary").map(|_| LegendaryActions {
            uses: m.get("legendaryActions").and_then(as_i32).unwrap_or(3),
            uses_lair: m.get("legendaryActionsLair").and_then(as_i32),
            header: m.get("legendaryHeader").cloned(),
        }),
        mythic_header: m.get("mythicHeader").cloned(),
        spellcasting: spellcasting(m.get("spellcasting"), &mut w),
        spellcasting_ability: None,
        actions: Vec::new(),
        auto_damage: false,
        class: None,
        feature_choices: Vec::new(),
        race: None,
        background: None,
        name,
    };
    Ok(Conversion {
        creature,
        warnings: w.0,
    })
}

struct Warnings(Vec<String>);

impl Warnings {
    /// Records a warning and returns `None`, for use in `or_else`.
    fn add<T>(&mut self, message: String) -> Option<T> {
        self.0.push(message);
        None
    }
}

fn as_i32(value: &Value) -> Option<i32> {
    match value {
        Value::Number(n) => n.as_i64().and_then(|n| i32::try_from(n).ok()),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        Some(Value::String(s)) => vec![s.clone()],
        _ => Vec::new(),
    }
}

fn text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
}

fn creature_type(value: Option<&Value>) -> CreatureType {
    let mut result = CreatureType {
        kinds: Vec::new(),
        tags: Vec::new(),
        swarm_of: None,
    };
    match value {
        Some(Value::String(kind)) => result.kinds.push(kind.clone()),
        Some(Value::Object(t)) => {
            match t.get("type") {
                Some(Value::String(kind)) => result.kinds.push(kind.clone()),
                // {"choose": ["celestial", "fiend"]}
                Some(Value::Object(choice)) => result.kinds = strings(choice.get("choose")),
                _ => {}
            }
            for tag in t
                .get("tags")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                match tag {
                    Value::String(s) => result.tags.push(s.clone()),
                    Value::Object(o) => {
                        let prefix = o.get("prefix").and_then(Value::as_str).unwrap_or("");
                        let name = o.get("tag").and_then(Value::as_str).unwrap_or("");
                        result
                            .tags
                            .push(format!("{prefix} {name}").trim().to_owned());
                    }
                    _ => {}
                }
            }
            result.swarm_of = t
                .get("swarmSize")
                .and_then(Value::as_str)
                .and_then(Size::from_code);
        }
        _ => {}
    }
    result
}

fn alignment(value: Option<&Value>) -> (Vec<String>, Option<String>) {
    let Some(Value::Array(items)) = value else {
        return (Vec::new(), None);
    };
    let mut codes = Vec::new();
    let mut notes = Vec::new();
    for item in items {
        match item {
            Value::String(code) => codes.push(code.clone()),
            Value::Object(o) => {
                // Alternatives ("50% chaotic good, 50% neutral evil") become text; the first
                // set of codes is kept as the main alignment.
                let these = strings(o.get("alignment"));
                if codes.is_empty() {
                    codes = these.clone();
                }
                if let Some(special) = text(o.get("special")) {
                    notes.push(special);
                } else {
                    let chance = o.get("chance").and_then(as_i32);
                    let note = text(o.get("note"));
                    let mut part = these.join(" ");
                    if let Some(c) = chance {
                        part = format!("{part} ({c}%)");
                    }
                    if let Some(n) = note {
                        part = format!("{part} {n}");
                    }
                    if chance.is_some() || o.contains_key("note") {
                        notes.push(part.trim().to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    let note = (!notes.is_empty()).then(|| notes.join("; "));
    (codes, note)
}

fn armor_class(value: Option<&Value>, w: &mut Warnings) -> Vec<ArmorClass> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            Value::Number(_) => Some(ArmorClass {
                value: as_i32(item),
                from: Vec::new(),
                condition: None,
                special: None,
            }),
            Value::Object(o) => Some(ArmorClass {
                value: o.get("ac").and_then(as_i32),
                from: strings(o.get("from")),
                condition: text(o.get("condition")),
                special: text(o.get("special")),
            }),
            other => w.add(format!("armor class {other}")),
        })
        .collect()
}

fn hit_points(value: Option<&Value>, w: &mut Warnings) -> HitPoints {
    match value {
        Some(Value::Object(o)) => HitPoints {
            average: o.get("average").and_then(as_i32),
            formula: text(o.get("formula")),
            special: text(o.get("special")),
        },
        Some(other) => {
            w.0.push(format!("hit points {other}"));
            HitPoints::default()
        }
        None => HitPoints::default(),
    }
}

fn speed(value: Option<&Value>, w: &mut Warnings) -> Speed {
    let mut speed = Speed::default();
    let Some(value) = value else {
        return speed;
    };
    let Value::Object(o) = value else {
        match as_i32(value) {
            Some(distance) => {
                speed.walk = Some(SpeedValue {
                    distance,
                    condition: None,
                })
            }
            None => w.0.push(format!("speed {value}")),
        }
        return speed;
    };
    let read = |v: &Value| -> Option<SpeedValue> {
        match v {
            Value::Object(s) => Some(SpeedValue {
                distance: s.get("number").and_then(as_i32)?,
                condition: text(s.get("condition")),
            }),
            // `true` means "equal to walking speed".
            other => as_i32(other).map(|distance| SpeedValue {
                distance,
                condition: None,
            }),
        }
    };
    for (key, v) in o {
        match key.as_str() {
            "walk" => speed.walk = read(v),
            "fly" => speed.fly = read(v),
            "swim" => speed.swim = read(v),
            "climb" => speed.climb = read(v),
            "burrow" => speed.burrow = read(v),
            "canHover" => speed.can_hover = v.as_bool().unwrap_or(false),
            _ => speed.notes.push(format!("{key}: {v}")),
        }
    }
    speed
}

fn initiative(value: Option<&Value>) -> Initiative {
    match value {
        Some(Value::Object(o)) => Initiative {
            proficiency: o.get("proficiency").and_then(as_i32).unwrap_or(0),
            bonus: o.get("initiative").and_then(as_i32),
            advantage: o.get("advantageMode").and_then(Value::as_str) == Some("adv"),
        },
        Some(other) => Initiative {
            bonus: as_i32(other),
            ..Initiative::default()
        },
        None => Initiative::default(),
    }
}

fn abilities(m: &Map<String, Value>, w: &mut Warnings) -> AbilityScores {
    let mut scores = AbilityScores::default();
    for ability in Ability::ALL {
        match m.get(ability.code()).and_then(as_i32) {
            Some(score) => scores.set(ability, score),
            None => w.0.push(format!("no {} score", ability.code())),
        }
    }
    scores
}

static LEADING_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*([+-−]?\s*\d+)\s*(.*?)\s*$").unwrap_or_else(|_| unreachable!())
});

/// "+10" → 10; "+4 (+6 while in snake form)" → 4 with a note; "+2 plus PB" → text only,
/// because the number isn't the whole bonus.
fn declared(text: &str) -> Declared {
    let Some(c) = LEADING_NUMBER.captures(text) else {
        return Declared {
            bonus: None,
            note: Some(text.trim().to_owned()),
        };
    };
    let number = c[1].replace(['+', ' '], "").replace('−', "-");
    let rest = c[2].to_owned();
    let bonus = number.parse().ok();
    if rest.is_empty() {
        Declared { bonus, note: None }
    } else if rest.starts_with('(') {
        Declared {
            bonus,
            note: Some(rest),
        }
    } else {
        Declared {
            bonus: None,
            note: Some(text.trim().to_owned()),
        }
    }
}

fn declared_map<K: Ord>(
    value: Option<&Value>,
    parse: impl Fn(&str) -> Option<K>,
    w: &mut Warnings,
    what: &str,
) -> BTreeMap<K, Declared> {
    let Some(Value::Object(o)) = value else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for (key, v) in o {
        if key == "other" || key == "special" {
            continue; // see skill_notes
        }
        match (parse(key), v.as_str()) {
            (Some(k), Some(text)) => {
                out.insert(k, declared(text));
            }
            _ => w.0.push(format!("{what} {key}: {v}")),
        }
    }
    out
}

fn skill_notes(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Object(o)) = value else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    if let Some(special) = text(o.get("special")) {
        notes.push(special);
    }
    for other in o
        .get("other")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(Value::Object(one_of)) = other.get("oneOf") {
            let list: Vec<String> = one_of
                .iter()
                .map(|(skill, bonus)| format!("{skill} {}", bonus.as_str().unwrap_or("")))
                .collect();
            notes.push(format!("one of: {}", list.join(", ")));
        }
    }
    notes
}

static RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)\s*(?:ft|feet|foot)").unwrap_or_else(|_| unreachable!()));

fn sense(text: &str) -> Sense {
    let plain = strip_tags(text);
    let first = plain
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let kind = match first.as_str() {
        "blindsight" => SenseKind::Blindsight,
        "darkvision" => SenseKind::Darkvision,
        "tremorsense" => SenseKind::Tremorsense,
        "truesight" => SenseKind::Truesight,
        _ => SenseKind::Other,
    };
    Sense {
        kind,
        range: RANGE.captures(&plain).and_then(|c| c[1].parse().ok()),
        text: text.to_owned(),
    }
}

fn damage_defenses(value: Option<&Value>, key: &str, w: &mut Warnings) -> Vec<DamageDefense> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    let mut plain = Vec::new();
    let mut out = Vec::new();
    for item in items {
        match item {
            Value::String(s) => match DamageType::parse(&strip_tags(s)) {
                Some(t) => plain.push(t),
                None => out.push(DamageDefense {
                    types: Vec::new(),
                    pre_note: None,
                    note: None,
                    conditional: false,
                    special: Some(s.clone()),
                }),
            },
            Value::Object(o) => {
                if let Some(special) = text(o.get("special")) {
                    out.push(DamageDefense {
                        types: Vec::new(),
                        pre_note: None,
                        note: None,
                        conditional: false,
                        special: Some(special),
                    });
                    continue;
                }
                let mut types = Vec::new();
                let mut nested = Vec::new();
                for t in o.get(key).and_then(Value::as_array).into_iter().flatten() {
                    if t.is_object() {
                        // A qualified group inside a group: its own entry, after this one.
                        nested.push(t.clone());
                        continue;
                    }
                    match t
                        .as_str()
                        .map(strip_tags)
                        .as_deref()
                        .and_then(DamageType::parse)
                    {
                        Some(t) => types.push(t),
                        None => w.0.push(format!("{key} {t}")),
                    }
                }
                out.push(DamageDefense {
                    types,
                    pre_note: text(o.get("preNote")),
                    note: text(o.get("note")),
                    conditional: o.get("cond").and_then(Value::as_bool).unwrap_or(false),
                    special: None,
                });
                if !nested.is_empty() {
                    out.extend(damage_defenses(Some(&Value::Array(nested)), key, w));
                }
            }
            other => w.0.push(format!("{key} {other}")),
        }
    }
    if !plain.is_empty() {
        out.insert(
            0,
            DamageDefense {
                types: plain,
                pre_note: None,
                note: None,
                conditional: false,
                special: None,
            },
        );
    }
    out
}

fn condition_defenses(value: Option<&Value>, w: &mut Warnings) -> Vec<ConditionDefense> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    let mut plain = Vec::new();
    let mut out = Vec::new();
    let parse = |s: &str| Condition::parse(&strip_tags(s));
    for item in items {
        match item {
            Value::String(s) => match parse(s) {
                Some(c) => plain.push(c),
                None => out.push(ConditionDefense {
                    conditions: Vec::new(),
                    note: None,
                    conditional: false,
                    special: Some(s.clone()),
                }),
            },
            Value::Object(o) => {
                if let Some(special) = text(o.get("special")) {
                    out.push(ConditionDefense {
                        conditions: Vec::new(),
                        note: None,
                        conditional: false,
                        special: Some(special),
                    });
                    continue;
                }
                let conditions = strings(o.get("conditionImmune"))
                    .iter()
                    .filter_map(|s| parse(s).or_else(|| w.add(format!("condition {s}"))))
                    .collect();
                let pre = text(o.get("preNote"));
                let note = text(o.get("note"));
                out.push(ConditionDefense {
                    conditions,
                    note: match (pre, note) {
                        (Some(p), Some(n)) => Some(format!("{p} {n}")),
                        (p, n) => p.or(n),
                    },
                    conditional: o.get("cond").and_then(Value::as_bool).unwrap_or(false),
                    special: None,
                });
            }
            other => w.0.push(format!("conditionImmune {other}")),
        }
    }
    if !plain.is_empty() {
        out.insert(
            0,
            ConditionDefense {
                conditions: plain,
                note: None,
                conditional: false,
                special: None,
            },
        );
    }
    out
}

fn gear(value: Option<&Value>) -> Vec<Gear> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            Value::String(s) => Some(Gear {
                item: s.clone(),
                quantity: 1,
                display_name: None,
            }),
            Value::Object(o) => Some(Gear {
                item: text(o.get("item"))?,
                quantity: o.get("quantity").and_then(as_i32).unwrap_or(1),
                display_name: text(o.get("displayName")),
            }),
            _ => None,
        })
        .collect()
}

fn challenge(value: Option<&Value>) -> Option<Challenge> {
    let rating = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .map(|s| ChallengeRating(s.to_owned()))
    };
    match value? {
        Value::String(cr) => Some(Challenge {
            rating: ChallengeRating(cr.clone()),
            xp: None,
            xp_lair: None,
            lair_rating: None,
            coven_rating: None,
        }),
        Value::Object(o) => Some(Challenge {
            rating: rating(o.get("cr"))?,
            xp: o.get("xp").and_then(Value::as_i64),
            xp_lair: o.get("xpLair").and_then(Value::as_i64),
            lair_rating: rating(o.get("lair")),
            coven_rating: rating(o.get("coven")),
        }),
        _ => None,
    }
}

const SECTIONS: [(&str, Section); 6] = [
    ("trait", Section::Trait),
    ("action", Section::Action),
    ("bonus", Section::BonusAction),
    ("reaction", Section::Reaction),
    ("legendary", Section::Legendary),
    ("mythic", Section::Mythic),
];

fn features(m: &Map<String, Value>) -> Vec<Feature> {
    let mut out = Vec::new();
    for (key, section) in SECTIONS {
        for item in m.get(key).and_then(Value::as_array).into_iter().flatten() {
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let entries = item
                .get("entries")
                .cloned()
                .unwrap_or(Value::Array(Vec::new()));
            out.push(Feature {
                section,
                rollables: extract(&entries),
                uses: uses_from_name(&name),
                cost: cost_from_name(&name),
                entries,
                name,
            });
        }
    }
    out
}

fn section_from_display(display: Option<&str>) -> Section {
    match display {
        Some("action") => Section::Action,
        Some("bonus") => Section::BonusAction,
        Some("reaction") => Section::Reaction,
        Some("legendary") => Section::Legendary,
        Some("mythic") => Section::Mythic,
        _ => Section::Trait,
    }
}

fn spellcasting(value: Option<&Value>, w: &mut Warnings) -> Vec<Spellcasting> {
    let Some(Value::Array(blocks)) = value else {
        return Vec::new();
    };
    blocks
        .iter()
        .filter_map(Value::as_object)
        .map(|b| spellcasting_block(b, w))
        .collect()
}

fn spellcasting_block(b: &Map<String, Value>, w: &mut Warnings) -> Spellcasting {
    let header = b
        .get("headerEntries")
        .cloned()
        .unwrap_or(Value::Array(Vec::new()));
    let (mut save_dc, mut attack_bonus) = (None, None);
    let mut header_strings = Vec::new();
    collect(&header, &mut header_strings);
    for s in header_strings {
        for token in tokenize(&s) {
            if let Token::Tag { name, args } = token {
                let n = args
                    .first()
                    .and_then(|a| a.trim().trim_start_matches('+').parse().ok());
                match name {
                    "dc" if save_dc.is_none() => save_dc = n,
                    "hit" if attack_bonus.is_none() => attack_bonus = n,
                    _ => {}
                }
            }
        }
    }

    let mut groups = Vec::new();
    if let Some(will) = b.get("will") {
        groups.push(SpellGroup {
            frequency: SpellFrequency::AtWill,
            spells: spell_list(will),
        });
    }
    let per =
        |key: &str, make: &dyn Fn(i32, bool) -> SpellFrequency, groups: &mut Vec<SpellGroup>| {
            if let Some(Value::Object(by_count)) = b.get(key) {
                for (count, spells) in by_count {
                    let each = count.ends_with('e');
                    let times = count.trim_end_matches('e').parse().unwrap_or(1);
                    groups.push(SpellGroup {
                        frequency: make(times, each),
                        spells: spell_list(spells),
                    });
                }
            }
        };
    per(
        "daily",
        &|times, each| SpellFrequency::Daily { times, each },
        &mut groups,
    );
    per(
        "rest",
        &|times, each| SpellFrequency::Rest {
            times,
            each,
            long: false,
        },
        &mut groups,
    );
    per(
        "restLong",
        &|times, each| SpellFrequency::Rest {
            times,
            each,
            long: true,
        },
        &mut groups,
    );
    per(
        "recharge",
        &|min, _| SpellFrequency::Recharge { min },
        &mut groups,
    );
    per(
        "legendary",
        &|cost, _| SpellFrequency::Legendary { cost },
        &mut groups,
    );
    if let Some(Value::Object(levels)) = b.get("spells") {
        for (level, group) in levels {
            groups.push(SpellGroup {
                frequency: SpellFrequency::Level {
                    level: level.parse().unwrap_or(0),
                    slots: group.get("slots").and_then(as_i32),
                },
                spells: spell_list(group.get("spells").unwrap_or(&Value::Null)),
            });
        }
    }
    for key in ["weekly", "monthly", "yearly", "charges", "ritual"] {
        if let Some(Value::Object(by_count)) = b.get(key) {
            for (count, spells) in by_count {
                groups.push(SpellGroup {
                    frequency: SpellFrequency::Other {
                        text: format!("{key} {count}"),
                    },
                    spells: spell_list(spells),
                });
            }
        } else if let Some(Value::Array(_)) = b.get(key) {
            groups.push(SpellGroup {
                frequency: SpellFrequency::Other {
                    text: key.to_owned(),
                },
                spells: spell_list(b.get(key).unwrap_or(&Value::Null)),
            });
        }
    }

    let name = b
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Spellcasting")
        .to_owned();
    let ability = b
        .get("ability")
        .and_then(Value::as_str)
        .and_then(Ability::parse);
    if b.get("ability").is_some() && ability.is_none() {
        w.0.push(format!("spellcasting ability in {name}"));
    }
    Spellcasting {
        section: section_from_display(b.get("displayAs").and_then(Value::as_str)),
        ability,
        save_dc,
        attack_bonus,
        header,
        footer: b.get("footerEntries").cloned().unwrap_or(Value::Null),
        groups,
        list_hidden: b
            .get("hidden")
            .and_then(Value::as_array)
            .is_some_and(|h| !h.is_empty()),
        name,
    }
}

fn collect(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
        Value::Object(o) => o.values().for_each(|v| collect(v, out)),
        _ => {}
    }
}

fn spell_list(value: &Value) -> Vec<SpellRef> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(spell_ref)
        .collect()
}

/// `{@spell Fireball|XPHB} (level 5 version)` → Fireball, XPHB, "(level 5 version)".
fn spell_ref(text: &str) -> SpellRef {
    let tokens = tokenize(text);
    let mut spell = None;
    let mut rest = String::new();
    for token in &tokens {
        match token {
            Token::Tag {
                name: "spell",
                args,
            } if spell.is_none() => {
                let name = args
                    .first()
                    .map(|s| s.trim().to_owned())
                    .unwrap_or_default();
                let source = args.get(1).map(|s| s.trim()).filter(|s| !s.is_empty());
                spell = Some((name, source.map(str::to_owned)));
            }
            Token::Text(t) => rest.push_str(t),
            _ => rest.push_str(&strip_tags(&render(token))),
        }
    }
    let note = Some(rest.trim().to_owned()).filter(|n| !n.is_empty());
    match spell {
        Some((name, source)) => SpellRef { name, source, note },
        None => SpellRef {
            name: strip_tags(text).trim().to_owned(),
            source: None,
            note: None,
        },
    }
}

/// Puts a tag token back into its source form, for [`strip_tags`].
fn render(token: &Token<'_>) -> String {
    match token {
        Token::Text(t) => (*t).to_owned(),
        Token::Tag { name, args } => format!("{{@{name} {}}}", args.join("|")),
        Token::Variable(v) => format!("{{={v}}}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_bonuses() {
        assert_eq!(
            declared("+10"),
            Declared {
                bonus: Some(10),
                note: None
            }
        );
        assert_eq!(
            declared("-1"),
            Declared {
                bonus: Some(-1),
                note: None
            }
        );
        assert_eq!(
            declared("+4 (+6 while in snake form)"),
            Declared {
                bonus: Some(4),
                note: Some("(+6 while in snake form)".into())
            }
        );
        assert_eq!(
            declared("+2 plus PB"),
            Declared {
                bonus: None,
                note: Some("+2 plus PB".into())
            }
        );
    }

    #[test]
    fn spell_refs() {
        assert_eq!(
            spell_ref("{@spell Fireball|XPHB} (level 5 version)"),
            SpellRef {
                name: "Fireball".into(),
                source: Some("XPHB".into()),
                note: Some("(level 5 version)".into())
            }
        );
        assert_eq!(
            spell_ref("{@spell mage hand}"),
            SpellRef {
                name: "mage hand".into(),
                source: None,
                note: None
            }
        );
        assert_eq!(spell_ref("hold monster").name, "hold monster");
    }

    #[test]
    fn senses() {
        let s = sense("blindsight 30 ft. (blind beyond this radius)");
        assert_eq!((s.kind, s.range), (SenseKind::Blindsight, Some(30)));
        assert_eq!(sense("Truesight 120 ft.").kind, SenseKind::Truesight);
        assert_eq!(sense("{@sense darkvision} 60 ft.").range, Some(60));
    }
}
