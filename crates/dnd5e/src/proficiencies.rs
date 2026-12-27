//! What a race, background or class makes a character proficient in (docs/CLASS_SHEETS.md §6.9).
//!
//! 5etools already stores this as data (`"skillProficiencies": [{"perception": true}]`),
//! so nothing is read from the prose. [`race`], [`background`] and [`class`] turn those fields into
//! [`Grant`]s; the few races whose text says more than their data are in [`CORRECTIONS`].

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use std::collections::BTreeMap;

use crate::core::{Proficiency, Skill};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantKind {
    Skill,
    Armor,
    Weapon,
    Tool,
    Language,
    /// A feat, which only backgrounds give.
    Feat,
}

/// One proficiency. `value` is a stable code for skills (`sleight_of_hand`), armor
/// (`light`, `medium`, `heavy`, `shield`), weapon groups (`simple`, `martial`) and
/// languages (`deep speech`; `other` when only the book's text names it), and the
/// compendium's own lowercase name for single weapons and tools (`thieves' tools`). A feat's is its compendium key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub kind: GrantKind,
    pub value: String,
}

impl Grant {
    pub fn new(kind: GrantKind, value: &str) -> Grant {
        Grant {
            kind,
            value: value.to_owned(),
        }
    }

    pub fn skill(skill: Skill) -> Grant {
        Grant::new(GrantKind::Skill, &skill.fivetools_name().replace(' ', "_"))
    }

    pub fn as_skill(&self) -> Option<Skill> {
        (self.kind == GrantKind::Skill)
            .then(|| Skill::parse(&self.value))
            .flatten()
    }
}

/// "Choose `count` of these."
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantChoice {
    pub count: usize,
    pub options: Vec<Grant>,
}

/// Everything a race or background gives: what everyone with it gets, and what the player picks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grants {
    pub fixed: Vec<Grant>,
    pub choices: Vec<GrantChoice>,
}

/// Races whose text gives a proficiency their data leaves out: key, field, value.
/// Checked against every imported race (docs/CLASS_SHEETS.md §6.9).
const CORRECTIONS: &[(&str, &str, &str)] = &[
    ("dhampir|vrgr", "skillProficiencies", r#"[{"any": 2}]"#),
    ("reborn|vrgr", "skillProficiencies", r#"[{"any": 2}]"#),
    (
        "khoravar|efa",
        "skillToolLanguageProficiencies",
        r#"[{"choose": [{"from": ["anySkill", "anyTool"]}]}]"#,
    ),
];

const ARTISANS_TOOLS: &[&str] = &[
    "alchemist's supplies",
    "brewer's supplies",
    "calligrapher's supplies",
    "carpenter's tools",
    "cartographer's tools",
    "cobbler's tools",
    "cook's utensils",
    "glassblower's tools",
    "jeweler's tools",
    "leatherworker's tools",
    "mason's tools",
    "painter's supplies",
    "potter's tools",
    "smith's tools",
    "tinker's tools",
    "weaver's tools",
    "woodcarver's tools",
];

const INSTRUMENTS: &[&str] = &[
    "bagpipes",
    "drum",
    "dulcimer",
    "flute",
    "horn",
    "lute",
    "lyre",
    "pan flute",
    "shawm",
    "viol",
];

const GAMING_SETS: &[&str] = &[
    "dice set",
    "dragonchess set",
    "playing card set",
    "three-dragon ante set",
];

const OTHER_TOOLS: &[&str] = &[
    "disguise kit",
    "forgery kit",
    "herbalism kit",
    "navigator's tools",
    "poisoner's kit",
    "thieves' tools",
    "vehicles (land)",
    "vehicles (water)",
];

const MARTIAL_WEAPONS: &[&str] = &[
    "battleaxe",
    "blowgun",
    "flail",
    "glaive",
    "greataxe",
    "greatsword",
    "halberd",
    "hand crossbow",
    "heavy crossbow",
    "lance",
    "longbow",
    "longsword",
    "maul",
    "morningstar",
    "net",
    "pike",
    "rapier",
    "scimitar",
    "shortsword",
    "trident",
    "war pick",
    "warhammer",
    "whip",
];

/// Standard and exotic: the books say "one language of your choice", so a pick isn't
/// limited to the standard ones, whatever the data's `anyStandard` suggests.
const LANGUAGES: &[&str] = &[
    "abyssal",
    "celestial",
    "common",
    "deep speech",
    "draconic",
    "dwarvish",
    "elvish",
    "giant",
    "gnomish",
    "goblin",
    "halfling",
    "infernal",
    "orc",
    "primordial",
    "sylvan",
    "undercommon",
];

/// Everything a group name (`any`, `anyArtisansTool`, …) stands for; empty when unknown.
fn group(kind: GrantKind, name: &str) -> Vec<Grant> {
    let lists: &[&[&str]] = match (kind, name) {
        (GrantKind::Skill, "any" | "anySkill") => {
            return Skill::ALL.into_iter().map(Grant::skill).collect();
        }
        (GrantKind::Tool, "any" | "anyTool") => {
            &[ARTISANS_TOOLS, GAMING_SETS, INSTRUMENTS, OTHER_TOOLS]
        }
        (GrantKind::Tool, "anyArtisansTool") => &[ARTISANS_TOOLS],
        (GrantKind::Tool, "anyMusicalInstrument") => &[INSTRUMENTS],
        (GrantKind::Tool, "anyGamingSet") => &[GAMING_SETS],
        (GrantKind::Language, "any" | "anyLanguage" | "anyStandard" | "anyExotic") => &[LANGUAGES],
        _ => &[],
    };
    lists
        .iter()
        .flat_map(|list| list.iter())
        .map(|value| Grant::new(kind, value))
        .collect()
}

/// One named proficiency as 5etools writes it: `perception`, `longsword|phb`.
fn named(kind: GrantKind, text: &str) -> Option<Grant> {
    if kind == GrantKind::Skill {
        return Skill::parse(text).map(Grant::skill);
    }
    let name = text.split('|').next()?.trim().to_lowercase();
    (!name.is_empty()).then(|| Grant::new(kind, &name))
}

/// The group some lists name in the singular ("a gaming set or a musical instrument").
fn group_alias(kind: GrantKind, name: &str) -> &str {
    match (kind, name) {
        (GrantKind::Tool, "gaming set") => "anyGamingSet",
        (GrantKind::Tool, "musical instrument") => "anyMusicalInstrument",
        (GrantKind::Tool, "artisan's tools") => "anyArtisansTool",
        _ => name,
    }
}

/// An option of a choice: one proficiency, or every one in a group.
fn option(kind: GrantKind, text: &str) -> Vec<Grant> {
    let name = group_alias(kind, text);
    if name.starts_with("any") {
        group(kind, name)
    } else {
        named(kind, name).into_iter().collect()
    }
}

fn count(value: Option<&Value>) -> usize {
    value
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(1)
}

/// Reads one `{"perception": true, "any": 1, "choose": {…}}`.
fn read(kind: GrantKind, set: &Map<String, Value>, out: &mut Grants) {
    for (name, value) in set {
        let name = group_alias(kind, name);
        let choice = if name == "choose" {
            let listed = value.get("from").and_then(Value::as_array);
            let martial = value
                .get("fromFilter")
                .and_then(Value::as_str)
                .is_some_and(|f| f.contains("type=martial weapon"));
            let options = if martial && kind == GrantKind::Weapon {
                MARTIAL_WEAPONS
                    .iter()
                    .map(|w| Grant::new(kind, w))
                    .collect()
            } else {
                listed
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .flat_map(|text| option(kind, text))
                    .collect()
            };
            GrantChoice {
                count: count(value.get("count")),
                options,
            }
        } else if name.starts_with("any") {
            GrantChoice {
                count: count(Some(value)),
                options: group(kind, name),
            }
        } else {
            if value.as_bool() == Some(true) {
                out.fixed.extend(named(kind, name));
            }
            continue;
        };
        out.choices.push(choice);
    }
}

/// What a race gives, from its compendium entry (a subrace's already includes its
/// parent's).
pub fn race(key: &str, data: &Value) -> Grants {
    let corrected = |field: &str| -> Option<Value> {
        let (_, _, value) = CORRECTIONS
            .iter()
            .find(|(k, f, _)| *k == key && *f == field)?;
        serde_json::from_str(value).ok()
    };
    // Several sets are alternatives; after merging a subrace, its own comes last.
    let last = |field: &str| -> Option<Value> {
        data.get(field)
            .cloned()
            .or_else(|| corrected(field))?
            .as_array()?
            .last()
            .cloned()
    };
    let mut out = Grants::default();
    for (field, kind) in [
        ("skillProficiencies", GrantKind::Skill),
        ("armorProficiencies", GrantKind::Armor),
        ("weaponProficiencies", GrantKind::Weapon),
        ("toolProficiencies", GrantKind::Tool),
        ("languageProficiencies", GrantKind::Language),
    ] {
        if let Some(Value::Object(set)) = last(field) {
            read(kind, &set, &mut out);
        }
    }
    // "Any combination of skills or tools."
    let mixed = last("skillToolLanguageProficiencies").unwrap_or(json!({}));
    for choice in mixed
        .get("choose")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let options = choice
            .get("from")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .flat_map(|name| group(mixed_kind(name), name))
            .collect();
        out.choices.push(GrantChoice {
            count: count(choice.get("count")),
            options,
        });
    }
    without_known(out)
}

/// What everyone already has isn't worth picking.
fn without_known(mut grants: Grants) -> Grants {
    let fixed = &grants.fixed;
    for choice in &mut grants.choices {
        choice.options.retain(|option| !fixed.contains(option));
    }
    grants
        .choices
        .retain(|c| c.count > 0 && !c.options.is_empty());
    grants
}

/// Adds what one of several alternative sets gives. The player isn't asked which set:
/// they pick from everything in them, as many as most sets give ("two from the House
/// Tool Proficiencies table").
fn add_either(sets: Vec<Grants>, out: &mut Grants) {
    if sets.len() < 2 {
        for set in sets {
            out.fixed.extend(set.fixed);
            out.choices.extend(set.choices);
        }
        return;
    }
    let sizes: Vec<usize> = sets
        .iter()
        .map(|s| s.fixed.len() + s.choices.iter().map(|c| c.count).sum::<usize>())
        .collect();
    let usual = sizes
        .iter()
        .copied()
        .max_by_key(|size| (sizes.iter().filter(|s| *s == size).count(), *size))
        .unwrap_or(1);
    let mut options: Vec<Grant> = Vec::new();
    for grant in sets.into_iter().flat_map(|s| {
        s.fixed
            .into_iter()
            .chain(s.choices.into_iter().flat_map(|c| c.options))
    }) {
        if !options.contains(&grant) {
            options.push(grant);
        }
    }
    out.choices.push(GrantChoice {
        count: usual,
        options,
    });
}

fn sets<'a>(data: &'a Value, field: &str) -> impl Iterator<Item = &'a Map<String, Value>> {
    data.get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

fn feat_categories(set: &Map<String, Value>) -> impl Iterator<Item = &str> {
    set.get("anyFromCategory")
        .and_then(|any| any.get("category")?.as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn feat_keys(set: &Map<String, Value>) -> impl Iterator<Item = String> {
    set.iter()
        .filter(|(_, given)| given.as_bool() == Some(true))
        .map(|(key, _)| key.to_lowercase())
}

/// A background's choices from several kinds at once.
const MIXED: &str = "skillToolLanguageProficiencies";

/// The feats a background's data names, by key, and the categories it lets the player
/// pick from (`DG`, the Dark Gifts).
pub fn background_feats(data: &Value) -> (Vec<String>, Vec<String>) {
    (
        sets(data, "feats").flat_map(feat_keys).collect(),
        sets(data, "feats")
            .flat_map(feat_categories)
            .map(str::to_owned)
            .collect(),
    )
}

/// What a background gives. `feats_in` lists the keys of a category's feats.
pub fn background(data: &Value, feats_in: impl Fn(&str) -> Vec<String>) -> Grants {
    let mut out = Grants::default();
    for (field, kind) in [
        ("skillProficiencies", GrantKind::Skill),
        ("toolProficiencies", GrantKind::Tool),
        ("languageProficiencies", GrantKind::Language),
    ] {
        // "Two languages or tools of your choice" also lists its languages by themselves.
        if kind != GrantKind::Skill && data.get(MIXED).is_some() {
            continue;
        }
        let read_set = |set| {
            let mut given = Grants::default();
            read(kind, set, &mut given);
            given
        };
        add_either(sets(data, field).map(read_set).collect(), &mut out);
    }
    // `{"anyLanguage": 1, "anyTool": 1}`: "two of your choice" from both.
    let mixed = sets(data, MIXED).map(|set| Grants {
        fixed: Vec::new(),
        choices: set
            .iter()
            .map(|(name, value)| GrantChoice {
                count: count(Some(value)),
                options: group(mixed_kind(name), name),
            })
            .collect(),
    });
    add_either(mixed.collect(), &mut out);
    let feat = |key: String| Grant::new(GrantKind::Feat, &key);
    let feats = sets(data, "feats").map(|set| {
        let any: Vec<Grant> = feat_categories(set).flat_map(&feats_in).map(feat).collect();
        Grants {
            fixed: feat_keys(set).map(feat).collect(),
            choices: (!any.is_empty())
                .then(|| GrantChoice {
                    count: count(set.get("anyFromCategory").and_then(|a| a.get("count"))),
                    options: any,
                })
                .into_iter()
                .collect(),
        }
    });
    add_either(feats.collect(), &mut out);
    without_known(out)
}

/// The kind of a group in a list that mixes them.
fn mixed_kind(name: &str) -> GrantKind {
    match name {
        "anySkill" => GrantKind::Skill,
        "anyLanguage" => GrantKind::Language,
        _ => GrantKind::Tool,
    }
}

/// Swaps the skills one origin (race or background) gave for its `new` ones, and returns
/// those that are now its own. A skill the character already had stays the player's; one
/// the `other` origin also gave belongs to both, and goes away with the last of them.
pub(crate) fn replace_skills(
    proficiencies: &mut BTreeMap<Skill, Proficiency>,
    old: Vec<Skill>,
    new: &[Skill],
    other: &[Skill],
) -> Vec<Skill> {
    let (mut given, gone): (Vec<_>, Vec<_>) = old.into_iter().partition(|s| new.contains(s));
    for skill in gone {
        if !other.contains(&skill) && proficiencies.get(&skill) == Some(&Proficiency::Proficient) {
            proficiencies.remove(&skill);
        }
    }
    for skill in new {
        if given.contains(skill) {
            continue;
        }
        if !proficiencies.contains_key(skill) {
            proficiencies.insert(*skill, Proficiency::Proficient);
            given.push(*skill);
        } else if other.contains(skill) {
            given.push(*skill);
        }
    }
    given
}

/// The armor, weapons and tools a class starts with. Its lists are written for reading:
/// what the player chooses there ("one type of artisan's tools of your choice") stays as
/// the book's text.
pub fn class(data: &Value) -> Vec<Grant> {
    let Some(starting) = data.get("startingProficiencies") else {
        return Vec::new();
    };
    [
        ("armor", GrantKind::Armor),
        ("weapons", GrantKind::Weapon),
        ("tools", GrantKind::Tool),
    ]
    .into_iter()
    .flat_map(|(field, kind)| {
        starting
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|v| v.get("optional").and_then(Value::as_bool) != Some(true))
            .filter_map(|v| v.as_str().or_else(|| v.get("proficiency")?.as_str()))
            .map(move |text| Grant::new(kind, &listed_name(text)))
    })
    .collect()
}

/// `{@item longsword|phb|longswords}` → `longsword`, the name races use too; anything
/// longer is a sentence and only loses its tags.
fn listed_name(text: &str) -> String {
    let single = text
        .strip_prefix("{@item ")
        .and_then(|rest| rest.strip_suffix('}'))
        .filter(|rest| !rest.contains('{'))
        .and_then(|rest| rest.split('|').next());
    match single {
        Some(name) => name.trim().to_lowercase(),
        None => leiqvtt_compendium::strip_tags(text),
    }
}

/// Splits the player's picks over the choices, in order; the second value holds the
/// picks that fit nowhere (another race's, repeated, or too many).
pub fn assign(choices: &[GrantChoice], picks: &[Grant]) -> (Vec<Vec<Grant>>, Vec<Grant>) {
    let mut assigned: Vec<Vec<Grant>> = vec![Vec::new(); choices.len()];
    let mut rest = Vec::new();
    for pick in picks {
        let repeated = assigned.iter().flatten().any(|p| p == pick);
        let place = choices
            .iter()
            .zip(&mut assigned)
            .find(|(c, taken)| !repeated && taken.len() < c.count && c.options.contains(pick));
        match place {
            Some((_, taken)) => taken.push(pick.clone()),
            None => rest.push(pick.clone()),
        }
    }
    (assigned, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(grants: &[Grant], kind: GrantKind) -> Vec<&str> {
        grants
            .iter()
            .filter(|g| g.kind == kind)
            .map(|g| g.value.as_str())
            .collect()
    }

    #[test]
    fn an_elf_gets_its_skill_weapons_and_a_language_to_pick() {
        let elf = json!({
            "skillProficiencies": [{"perception": true, "sleight of hand": true}],
            "weaponProficiencies": [{"longsword|phb": true, "longbow|phb": true}],
            "languageProficiencies": [{"common": true, "elvish": true, "anyStandard": 1}],
        });
        let grants = race("elf (high)|phb", &elf);
        assert_eq!(
            values(&grants.fixed, GrantKind::Skill),
            ["perception", "sleight_of_hand"]
        );
        assert_eq!(grants.fixed[1].as_skill(), Some(Skill::SleightOfHand));
        let mut weapons = values(&grants.fixed, GrantKind::Weapon);
        weapons.sort_unstable();
        assert_eq!(weapons, ["longbow", "longsword"]);
        let [language] = grants.choices.as_slice() else {
            panic!("one choice: {:?}", grants.choices);
        };
        assert_eq!(language.count, 1);
        assert_eq!(language.options.len(), LANGUAGES.len() - 2, "not the known");
    }

    #[test]
    fn choices_come_from_lists_groups_and_filters() {
        let data = json!({
            "skillProficiencies": [{"stealth": true,
                "choose": {"from": ["insight", "survival"]}}],
            "toolProficiencies": [{"anyMusicalInstrument": 1}],
            "weaponProficiencies": [{"choose":
                {"fromFilter": "type=martial weapon|miscellaneous=mundane", "count": 2}}],
            "armorProficiencies": [{"light": true}],
        });
        let grants = race("x|tst", &data);
        let sizes: Vec<_> = grants
            .choices
            .iter()
            .map(|c| (c.count, c.options.len()))
            .collect();
        assert_eq!(sizes, [(1, 2), (2, MARTIAL_WEAPONS.len()), (1, 10)]);
        assert_eq!(values(&grants.fixed, GrantKind::Armor), ["light"]);

        let mixed = json!({"skillToolLanguageProficiencies":
            [{"choose": [{"from": ["anySkill", "anyTool"], "count": 2}]}]});
        let grants = race("x|tst", &mixed);
        assert_eq!(grants.choices[0].count, 2);
        assert!(
            grants.choices[0]
                .options
                .contains(&Grant::skill(Skill::Arcana))
        );
        assert!(
            grants.choices[0]
                .options
                .contains(&Grant::new(GrantKind::Tool, "lute"))
        );
    }

    #[test]
    fn a_merged_subrace_uses_its_own_languages() {
        let data = json!({"languageProficiencies":
            [{"common": true, "orc": true}, {"common": true, "goblin": true}]});
        assert_eq!(
            values(&race("x|tst", &data).fixed, GrantKind::Language),
            ["common", "goblin"]
        );
    }

    #[test]
    fn corrections_only_fill_what_the_data_leaves_out() {
        assert_eq!(race("dhampir|vrgr", &json!({})).choices[0].count, 2);
        assert_eq!(race("khoravar|efa", &json!({})).choices[0].count, 1);
        let fixed = json!({"skillProficiencies": [{"any": 1}]});
        assert_eq!(race("dhampir|vrgr", &fixed).choices[0].count, 1);
        for (key, field, value) in CORRECTIONS {
            assert!(
                serde_json::from_str::<Value>(value).is_ok(),
                "{key} {field}"
            );
        }
    }

    #[test]
    fn a_background_gives_and_offers() {
        let none = |_: &str| Vec::new();
        let data = json!({
            "skillProficiencies": [{"history": true, "choose": {"from": ["arcana", "religion"]}}],
            "toolProficiencies": [{"choose": {"from": ["musical instrument", "disguise kit"]}}],
            "languageProficiencies": [{"dwarvish": true}, {"anyStandard": 1}],
        });
        let grants = background(&data, none);
        assert_eq!(grants.fixed, [Grant::skill(Skill::History)]);
        let sizes: Vec<_> = grants
            .choices
            .iter()
            .map(|c| (c.count, c.options.len()))
            .collect();
        assert_eq!(
            sizes,
            [(1, 2), (1, INSTRUMENTS.len() + 1), (1, LANGUAGES.len())],
            "a group is opened up; Dwarvish or another one is a single choice"
        );

        // "Two from the table", whose lines aren't all the same size.
        let house = json!({"toolProficiencies": [
            {"smith's tools": true, "tinker's tools": true},
            {"disguise kit": true, "gaming set": true},
            {"vehicles (water)": true, "vehicles (air)": true, "navigator's tools": true}]});
        let grants = background(&house, none);
        assert!(grants.fixed.is_empty());
        assert_eq!(grants.choices[0].count, 2);
        assert_eq!(grants.choices[0].options.len(), 6 + GAMING_SETS.len());

        let custom = json!({"languageProficiencies": [{"anyStandard": 2}],
            "skillToolLanguageProficiencies":
            [{"anyLanguage": 2}, {"anyLanguage": 1, "anyTool": 1}, {"anyTool": 1}]});
        let [both] = background(&custom, none).choices.try_into().unwrap();
        assert_eq!(both.count, 2);
        assert!(
            both.options
                .contains(&Grant::new(GrantKind::Language, "orc"))
        );
        assert!(both.options.contains(&Grant::new(GrantKind::Tool, "lute")));
        assert_eq!(background(&json!({}), none), Grants::default());
    }

    #[test]
    fn a_background_gives_a_feat_or_a_choice_of_them() {
        let gifts = |category: &str| match category {
            "DG" => vec!["a|tst".to_owned(), "b|tst".to_owned()],
            _ => Vec::new(),
        };
        let feat = |key: &str| Grant::new(GrantKind::Feat, key);
        let one = json!({"feats": [{"Skilled|xphb": true}]});
        assert_eq!(background(&one, gifts).fixed, [feat("skilled|xphb")]);
        let either = json!({"feats": [{"survivor|tst": true},
            {"anyFromCategory": {"category": ["DG"]}}]});
        assert_eq!(
            background(&either, gifts),
            Grants {
                fixed: Vec::new(),
                choices: vec![GrantChoice {
                    count: 1,
                    options: vec![feat("survivor|tst"), feat("a|tst"), feat("b|tst")],
                }],
            }
        );
        assert_eq!(
            background_feats(&either),
            (vec!["survivor|tst".to_owned()], vec!["DG".to_owned()])
        );
    }

    #[test]
    fn a_class_lists_armor_weapons_and_tools() {
        let bard = json!({"startingProficiencies": {
            "armor": ["light", {"proficiency": "shield", "full": "shields (not metal)"}],
            "weapons": ["simple", "{@item longsword|phb|longswords}",
                {"proficiency": "firearms", "optional": true}],
            "tools": ["three {@item musical instrument|PHB|musical instruments} of your choice"],
        }});
        let grants = class(&bard);
        assert_eq!(values(&grants, GrantKind::Armor), ["light", "shield"]);
        assert_eq!(values(&grants, GrantKind::Weapon), ["simple", "longsword"]);
        assert_eq!(
            values(&grants, GrantKind::Tool),
            ["three musical instruments of your choice"]
        );
        assert!(class(&json!({})).is_empty());
    }

    #[test]
    fn picks_fill_their_choices_once() {
        let arcana = Grant::skill(Skill::Arcana);
        let lute = Grant::new(GrantKind::Tool, "lute");
        let choices = [
            GrantChoice {
                count: 1,
                options: vec![arcana.clone(), Grant::skill(Skill::History)],
            },
            GrantChoice {
                count: 1,
                options: vec![lute.clone()],
            },
        ];
        let (assigned, rest) = assign(&choices, &[lute.clone(), arcana.clone(), arcana.clone()]);
        assert_eq!(assigned, [vec![arcana.clone()], vec![lute]]);
        assert_eq!(rest, [arcana], "the same twice");
        let (_, rest) = assign(&choices, &[Grant::skill(Skill::Stealth)]);
        assert_eq!(rest.len(), 1, "not an option");
    }
}
