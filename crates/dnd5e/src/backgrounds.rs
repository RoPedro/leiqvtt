//! A character's background (docs/CLASS_SHEETS.md §6.11): which compendium entry it is,
//! the skills it put on the sheet, and the features among its named blocks.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::class_features::{FeatureAction, action_of};
use crate::core::Skill;
use crate::creature::Creature;
use crate::proficiencies::{Grant, replace_skills};

/// The kind a background's feature has among a sheet's features.
pub const BACKGROUND_FEATURE: &str = "background_feature";

/// How the books title a background's feature.
const TITLE: &str = "Feature: ";

/// The background a sheet follows, by compendium key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundChoice {
    /// `acolyte|phb`.
    pub background: String,
    /// What the player picked where the background gives a choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<Grant>,
    /// Skill proficiencies it put on the sheet, as in [`crate::races::RaceChoice`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<Skill>,
}

/// Something the background lets the character do. It isn't an entry of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundFeature {
    /// `acolyte|phb|shelter of the faithful`.
    pub key: String,
    pub name: String,
    pub action: Option<FeatureAction>,
    /// Its block of the entry, with the text.
    pub block: Value,
}

/// The features of a background, in the book's order. The rest of its text (specialties,
/// personality tables) only describes the character.
pub fn features(key: &str, data: &Value) -> Vec<BackgroundFeature> {
    let blocks: Vec<(&str, &Value)> = data
        .get("entries")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|block| Some((block.get("name")?.as_str()?, block)))
        .collect();
    // The mark is only a fallback: on the Rakdos Cultist it's on a flavor table instead of
    // the feature (docs/FINDINGS.md).
    let titled = blocks.iter().any(|(title, _)| title.contains(TITLE));
    let marked = |block: &Value| {
        !titled && block.pointer("/data/isFeature").and_then(Value::as_bool) == Some(true)
    };
    blocks
        .into_iter()
        .filter_map(|(title, block)| {
            // "Feature: Researcher", "Baldur's Gate Feature: Rumor Monger".
            let name = title.split_once(TITLE).map(|(_, name)| name);
            // Ravnica's guilds also add spells to the class's list.
            if name.is_none() && !title.ends_with("Guild Spells") && !marked(block) {
                return None;
            }
            let name = name.unwrap_or(title);
            Some(BackgroundFeature {
                key: format!("{key}|{}", name.to_lowercase()),
                name: name.to_owned(),
                action: action_of("", block),
                block: block.clone(),
            })
        })
        .collect()
}

/// Replaces the sheet's background and the skills it gave, picks included. Changes made to
/// the old one's features and feats don't carry over.
pub fn apply(creature: &mut Creature, background: Option<BackgroundChoice>, skills: &[Skill]) {
    let old = creature.background.take();
    if old.as_ref().map(|o| &o.background) != background.as_ref().map(|b| &b.background) {
        // A feat added by hand is stored as shown; anything else about one is a change to
        // a feat the background gave.
        creature.feature_choices.retain(|c| {
            c.kind != BACKGROUND_FEATURE && (c.kind != "feat" || c.shown == Some(true))
        });
    }
    let from_race = creature.race.as_ref().map_or(&[][..], |r| &r.skills);
    let given = replace_skills(
        &mut creature.skill_proficiencies,
        old.map(|o| o.skills).unwrap_or_default(),
        skills,
        from_race,
    );
    creature.background = background.map(|b| BackgroundChoice { skills: given, ..b });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Proficiency;
    use crate::races::{self, RaceChoice};
    use serde_json::json;

    #[test]
    fn features_are_told_from_descriptions() {
        let data = json!({"entries": [
            {"type": "list", "items": []},
            {"name": "Specialty", "entries": ["Roll."]},
            {"name": "Feature: Researcher", "entries": ["You know where to look."],
             "data": {"isFeature": true}},
            {"name": "Baldur's Gate Feature: Rumor Monger", "entries": ["You hear things."]},
            {"name": "A Flair for the Dramatic", "entries": ["Style."],
             "data": {"isFeature": true}},
            {"name": "Test Guild Spells", "entries": ["More spells."]},
            {"name": "Suggested Characteristics", "entries": ["Tables."]},
        ]});
        let found = features("sage|tst", &data);
        let names: Vec<_> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Researcher", "Rumor Monger", "Test Guild Spells"]);
        assert_eq!(found[0].key, "sage|tst|researcher");
        assert_eq!(found[0].block["entries"][0], "You know where to look.");
        assert!(features("x|tst", &json!({})).is_empty());
        let marked = json!({"entries": [{"name": "Knack", "data": {"isFeature": true}}]});
        assert_eq!(features("x|tst", &marked)[0].name, "Knack");
    }

    fn background(name: &str) -> Option<BackgroundChoice> {
        Some(BackgroundChoice {
            background: name.to_owned(),
            picks: Vec::new(),
            skills: Vec::new(),
        })
    }

    #[test]
    fn a_skill_the_race_gives_too_stays_until_both_are_gone() {
        let race = || {
            Some(RaceChoice {
                race: "elf|tst".to_owned(),
                subrace: None,
                picks: Vec::new(),
                skills: Vec::new(),
            })
        };
        let shared = [Skill::Perception];
        let has = |pc: &Creature| {
            pc.skill_proficiencies.get(&Skill::Perception) == Some(&Proficiency::Proficient)
        };

        let mut pc = Creature::character("Ana");
        races::apply(&mut pc, race(), &shared);
        apply(&mut pc, background("scout|tst"), &shared);
        races::apply(&mut pc, None, &[]);
        assert!(has(&pc), "the background still gives it");
        apply(&mut pc, None, &[]);
        assert!(!has(&pc));

        apply(&mut pc, background("scout|tst"), &shared);
        races::apply(&mut pc, race(), &shared);
        apply(&mut pc, None, &[]);
        assert!(has(&pc), "the race still gives it");
        races::apply(&mut pc, None, &[]);
        assert!(!has(&pc));

        // One the player ticked by hand belongs to neither.
        pc.skill_proficiencies
            .insert(Skill::Perception, Proficiency::Proficient);
        apply(&mut pc, background("scout|tst"), &shared);
        apply(&mut pc, None, &[]);
        assert!(has(&pc));
    }
}
