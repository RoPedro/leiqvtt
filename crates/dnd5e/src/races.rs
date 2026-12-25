//! A character's race and subrace (docs/CLASS_SHEETS.md §6.9): which compendium entries
//! are races, which are subraces of them, and the skills a race puts on the sheet.
//!
//! The importer stores each subrace as a race of its own, already merged with its parent
//! ("Elf (High)", as 5etools shows them), and each variant likewise ("Elf; Drow
//! Lineage"). Here they go back under their parent.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Proficiency, Skill};
use crate::creature::Creature;
use crate::proficiencies::Grant;
use crate::race_traits::RACE_TRAIT;

/// The race a sheet follows, by compendium key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceChoice {
    /// `elf|phb`.
    pub race: String,
    /// `elf (high)|phb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subrace: Option<String>,
    /// What the player picked where the race gives a choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<Grant>,
    /// Skill proficiencies the race put on the sheet: they go away with it. One the
    /// character already had isn't here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<Skill>,
}

impl RaceChoice {
    /// The entry whose rules apply: the subrace's includes its parent's.
    pub fn entry(&self) -> &str {
        self.subrace.as_deref().unwrap_or(&self.race)
    }
}

/// A race entry, with what links it to its parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceEntry {
    pub key: String,
    pub name: String,
    pub source: String,
    /// The race a subrace belongs to.
    base: Option<Id>,
    /// The entry this one is a variant of.
    version_of: Option<Id>,
    named_subrace: bool,
}

/// Lowercase name and source.
type Id = (String, String);

const BASE_SUFFIX: &str = " (Base)";

fn id(name: &str, source: &str) -> Id {
    (
        name.strip_suffix(BASE_SUFFIX)
            .unwrap_or(name)
            .to_lowercase(),
        source.to_lowercase(),
    )
}

impl RaceEntry {
    /// `data` needs `baseName`, `baseSource`, `subraceName` and `versionOf` when present.
    pub fn new(key: &str, name: &str, source: &str, data: &Value) -> RaceEntry {
        let text = |value: &Value, field: &str| Some(value.get(field)?.as_str()?.to_owned());
        let link = |value: &Value, name: &str, source: &str| {
            Some(id(&text(value, name)?, &text(value, source)?))
        };
        RaceEntry {
            key: key.to_owned(),
            name: name.to_owned(),
            source: source.to_owned(),
            base: link(data, "baseName", "baseSource"),
            version_of: data
                .get("versionOf")
                .and_then(|v| link(v, "name", "source")),
            named_subrace: text(data, "subraceName").is_some(),
        }
    }

    /// The race's name without the importer's "(Base)".
    pub fn race_name(&self) -> &str {
        self.name.strip_suffix(BASE_SUFFIX).unwrap_or(&self.name)
    }

    /// A race of its own. An unnamed subrace is one: it's the parent's plain version
    /// (the standard Human).
    fn is_race(&self) -> bool {
        self.version_of.is_none() && (self.base.is_none() || !self.named_subrace)
    }

    /// What its subraces call it.
    fn race_id(&self) -> Id {
        match &self.base {
            Some(base) if self.is_race() => base.clone(),
            _ => id(&self.name, &self.source),
        }
    }

    pub fn is_subrace_of(&self, race: &RaceEntry) -> bool {
        let parent = race.race_id();
        !self.is_race()
            && self.key != race.key
            && (self.base.as_ref() == Some(&parent) || self.version_of.as_ref() == Some(&parent))
    }

    /// The subrace's own part of its name: "Elf (High)" → "High".
    pub fn subrace_name(&self, race: &RaceEntry) -> &str {
        let (name, parent) = (self.name.as_str(), race.race_name());
        let inside = |open: &str| -> Option<&str> {
            name.strip_prefix(parent)?
                .strip_prefix(open)?
                .strip_suffix(')')
        };
        if let Some(own) = inside(" (") {
            return own;
        }
        // "Dragonborn (Chromatic; Black)" of "Dragonborn (Chromatic)".
        let nested = parent
            .strip_suffix(')')
            .and_then(|p| name.strip_prefix(p)?.strip_prefix("; ")?.strip_suffix(')'));
        nested
            .or_else(|| name.strip_prefix(parent)?.strip_prefix("; "))
            .unwrap_or(name)
    }
}

/// A race to choose, with its subraces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceGroup {
    pub race: RaceEntry,
    pub subraces: Vec<RaceEntry>,
}

/// Puts subraces under their races. Races, and each race's subraces, go book by book
/// (`book_place` gives a source's place), then by the name shown. A subrace whose race isn't
/// in the list (its book is hidden) stands on its own, so it can still be chosen.
pub fn group(entries: Vec<RaceEntry>, book_place: impl Fn(&str) -> usize) -> Vec<RaceGroup> {
    let (races, rest): (Vec<_>, Vec<_>) = entries.into_iter().partition(RaceEntry::is_race);
    let (versions, subraces): (Vec<_>, Vec<_>) =
        rest.into_iter().partition(|e| e.version_of.is_some());

    let mut groups: Vec<RaceGroup> = Vec::new();
    let mut places: HashMap<Id, usize> = HashMap::new();
    let add = |groups: &mut Vec<RaceGroup>, places: &mut HashMap<Id, usize>, race: RaceEntry| {
        places.insert(race.race_id(), groups.len());
        groups.push(RaceGroup {
            race,
            subraces: Vec::new(),
        });
    };
    for race in races {
        match places.get(&race.race_id()).copied() {
            // The plain version replaces the bare "(Base)" parent.
            Some(place) if race.base.is_some() => groups[place].race = race,
            Some(_) => {}
            None => add(&mut groups, &mut places, race),
        }
    }
    // Versions last: theirs may be a subrace that ended up on its own.
    for entry in subraces.into_iter().chain(versions) {
        let place = [&entry.base, &entry.version_of]
            .into_iter()
            .flatten()
            .find_map(|parent| places.get(parent).copied());
        match place {
            Some(place) => groups[place].subraces.push(entry),
            None => add(&mut groups, &mut places, entry),
        }
    }
    // The source and key only settle ties, so equal places never mix two books.
    let order = |e: &RaceEntry, name: &str| {
        (
            book_place(&e.source),
            e.source.to_lowercase(),
            name.to_lowercase(),
            e.key.clone(),
        )
    };
    groups.sort_by_cached_key(|g| order(&g.race, g.race.race_name()));
    for RaceGroup { race, subraces } in &mut groups {
        subraces.sort_by_cached_key(|e| order(e, e.subrace_name(race)));
    }
    groups
}

/// Replaces the sheet's race. Skills the old one gave and the new one doesn't go away;
/// new ones are added. Proficiencies set by hand, expertise included, are left alone.
/// `skills` is what the new race gives, picks included.
pub fn apply(creature: &mut Creature, race: Option<RaceChoice>, skills: &[Skill]) {
    // Changes made to the old race's traits don't carry over to the new one's.
    if creature.race.as_ref().map(RaceChoice::entry) != race.as_ref().map(RaceChoice::entry) {
        creature.feature_choices.retain(|c| c.kind != RACE_TRAIT);
    }
    let given = creature
        .race
        .take()
        .map(|old| old.skills)
        .unwrap_or_default();
    let proficiencies = &mut creature.skill_proficiencies;
    let (kept, gone): (Vec<_>, Vec<_>) = given.into_iter().partition(|s| skills.contains(s));
    for skill in gone {
        if proficiencies.get(&skill) == Some(&Proficiency::Proficient) {
            proficiencies.remove(&skill);
        }
    }
    let mut given = kept;
    for skill in skills {
        if !given.contains(skill) && !proficiencies.contains_key(skill) {
            proficiencies.insert(*skill, Proficiency::Proficient);
            given.push(*skill);
        }
    }
    creature.race = race.map(|race| RaceChoice {
        skills: given,
        ..race
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(name: &str, source: &str, data: Value) -> RaceEntry {
        let key = format!("{name}|{source}").to_lowercase();
        RaceEntry::new(&key, name, source, &data)
    }

    fn sub(name: &str, source: &str, base: &str, own: Option<&str>) -> RaceEntry {
        entry(
            name,
            source,
            json!({"baseName": base, "baseSource": "PHB", "subraceName": own}),
        )
    }

    fn version(name: &str, source: &str, of: &str) -> RaceEntry {
        entry(
            name,
            source,
            json!({"versionOf": {"name": of, "source": source}}),
        )
    }

    /// PHB, then EGW, FTD and XPHB.
    fn by_date(source: &str) -> usize {
        ["PHB", "EGW", "FTD", "XPHB"]
            .iter()
            .position(|s| *s == source)
            .unwrap_or(usize::MAX)
    }

    /// "Race (SOURCE): subrace (SOURCE), …" for each group.
    fn listed(groups: &[RaceGroup]) -> Vec<String> {
        groups
            .iter()
            .map(|g| {
                let subraces: Vec<String> = g
                    .subraces
                    .iter()
                    .map(|s| format!("{} ({})", s.subrace_name(&g.race), s.source))
                    .collect();
                format!(
                    "{} ({}): {}",
                    g.race.race_name(),
                    g.race.source,
                    subraces.join(", ")
                )
            })
            .collect()
    }

    #[test]
    fn subraces_and_variants_go_under_their_race() {
        let groups = group(
            vec![
                entry("Dragonborn (Chromatic)", "FTD", json!({})),
                version(
                    "Dragonborn (Chromatic; Black)",
                    "FTD",
                    "Dragonborn (Chromatic)",
                ),
                entry("Elf", "PHB", json!({})),
                entry("Elf", "XPHB", json!({})),
                sub("Elf (High)", "PHB", "Elf", Some("High")),
                sub("Elf (Pallid)", "EGW", "Elf", Some("Pallid")),
                version("Elf; Drow Lineage", "XPHB", "Elf"),
                sub("Human", "PHB", "Human", None),
                entry("Human (Base)", "PHB", json!({"subraceNames": ["Human"]})),
                sub("Human (Variant)", "PHB", "Human", Some("Variant")),
                sub("Elf (Wood)", "PHB", "Elf", Some("Wood")),
            ],
            by_date,
        );
        assert_eq!(
            listed(&groups),
            [
                "Elf (PHB): High (PHB), Wood (PHB), Pallid (EGW)",
                "Human (PHB): Variant (PHB)",
                "Dragonborn (Chromatic) (FTD): Black (FTD)",
                "Elf (XPHB): Drow Lineage (XPHB)",
            ]
        );
        assert_eq!(
            groups[1].race.key, "human|phb",
            "the plain Human, not the base"
        );
    }

    #[test]
    fn a_subrace_of_a_hidden_race_stands_alone_with_its_variants() {
        let mut black = sub(
            "Dragonborn (Draconblood; Black)",
            "EGW",
            "Dragonborn",
            Some("x"),
        );
        black.version_of = Some(id("Dragonborn (Draconblood)", "EGW"));
        let groups = group(
            vec![
                black.clone(),
                sub("Dragonborn (Draconblood)", "EGW", "Dragonborn", Some("x")),
            ],
            by_date,
        );
        assert_eq!(
            listed(&groups),
            ["Dragonborn (Draconblood) (EGW): Black (EGW)"]
        );
        // With the parent shown, both are its subraces.
        let dragonborn = sub("Dragonborn", "PHB", "Dragonborn", None);
        assert!(black.is_subrace_of(&dragonborn));
        assert_eq!(black.subrace_name(&dragonborn), "Draconblood; Black");
        assert!(!dragonborn.is_subrace_of(&dragonborn));
        assert!(!black.is_subrace_of(&entry("Elf", "PHB", json!({}))));
    }

    #[test]
    fn a_race_gives_its_skills_and_takes_them_back() {
        let choice = |race: &str| {
            Some(RaceChoice {
                race: race.to_owned(),
                subrace: None,
                picks: Vec::new(),
                skills: Vec::new(),
            })
        };
        let mut pc = Creature::character("Ana");
        pc.skill_proficiencies
            .insert(Skill::Stealth, Proficiency::Proficient);

        apply(
            &mut pc,
            choice("a|tst"),
            &[Skill::Perception, Skill::Stealth, Skill::Arcana],
        );
        assert_eq!(pc.skill_proficiencies.len(), 3);
        // Raised by hand: it's the player's now.
        pc.skill_proficiencies
            .insert(Skill::Arcana, Proficiency::Expertise);
        // Unticked by hand: a race that gives it too doesn't tick it again.
        pc.skill_proficiencies.remove(&Skill::Perception);
        apply(&mut pc, choice("b|tst"), &[Skill::Perception]);
        assert!(!pc.skill_proficiencies.contains_key(&Skill::Perception));

        apply(&mut pc, choice("c|tst"), &[Skill::Insight]);
        apply(&mut pc, None, &[]);
        assert_eq!(pc.race, None);
        assert_eq!(
            pc.skill_proficiencies.into_iter().collect::<Vec<_>>(),
            [
                (Skill::Arcana, Proficiency::Expertise),
                (Skill::Stealth, Proficiency::Proficient)
            ],
            "only what the race gave went away"
        );
    }
}
