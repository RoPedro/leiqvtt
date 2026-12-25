//! What a race or class makes a character proficient in (docs/CLASS_SHEETS.md §6.9).
//!
//! 5etools already stores this as data (`"skillProficiencies": [{"perception": true}]`),
//! so nothing is read from the prose. [`race`] and [`class`] turn those fields into
//! [`Grant`]s; the few races whose text says more than their data are in [`CORRECTIONS`].

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::core::Skill;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantKind {
    Skill,
    Armor,
    Weapon,
    Tool,
    Language,
}

/// One proficiency. `value` is a stable code for skills (`sleight_of_hand`), armor
/// (`light`, `medium`, `heavy`, `shield`), weapon groups (`simple`, `martial`) and
/// languages (`deep speech`; `other` when only the book's text names it), and the
/// compendium's own lowercase name for single weapons and tools (`thieves' tools`).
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

/// Everything a race gives: what every member gets, and what the player picks.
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

fn count(value: Option<&Value>) -> usize {
    value
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(1)
}

/// Reads one `{"perception": true, "any": 1, "choose": {…}}`.
fn read(kind: GrantKind, set: &Map<String, Value>, out: &mut Grants) {
    for (name, value) in set {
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
                    .filter_map(|v| named(kind, v.as_str()?))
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
            .flat_map(|name| {
                let kind = match name {
                    "anySkill" => GrantKind::Skill,
                    "anyLanguage" => GrantKind::Language,
                    _ => GrantKind::Tool,
                };
                group(kind, name)
            })
            .collect();
        out.choices.push(GrantChoice {
            count: count(choice.get("count")),
            options,
        });
    }
    // What everyone of this race already has isn't worth picking.
    let fixed = &out.fixed;
    for choice in &mut out.choices {
        choice.options.retain(|option| !fixed.contains(option));
    }
    out.choices.retain(|c| c.count > 0 && !c.options.is_empty());
    out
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
