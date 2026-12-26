//! A sheet's race (protocol `sheet_race`, docs/CLASS_SHEETS.md §6.9).
//!
//! The sheet stores which race and subrace apply, what the player picked, and which
//! skills came from it; everything else is read from the compendium each time, like the
//! class's features. Choosing follows what the game's compendium shows that user.

use leiqvtt_dnd5e::proficiencies::{self, Grant, GrantChoice, GrantKind, Grants};
use leiqvtt_dnd5e::race_traits::{self, RaceTrait};
use leiqvtt_dnd5e::races::{self, RaceChoice, RaceEntry};
use leiqvtt_dnd5e::{Creature, Skill};
use leiqvtt_protocol::{
    Campaign, CompendiumEntry, CompendiumEntrySummary, CompendiumRace, CompendiumRaceList,
    SetSheetRaceRequest, SheetClassInfo, SheetFeatureRef, SheetFeatures, SheetGrant,
    SheetGrantChoice, SheetGrantKind, SheetGrantLine, User,
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::compendium::browse::{self, Viewer};
use crate::live::Hub;
use crate::sheet_features::{self, check_visible};
use crate::sheets::{self, SheetError};

/// A sheet's race and subrace, as the compendium has them now.
pub(crate) struct LoadedRace {
    race: CompendiumEntry,
    subrace: Option<CompendiumEntry>,
    picks: Vec<Grant>,
}

/// The sheet's race, or nothing when it has none (or its book was removed).
pub(crate) async fn load(
    pool: &SqlitePool,
    creature: &Creature,
) -> Result<Option<LoadedRace>, sqlx::Error> {
    let Some(choice) = &creature.race else {
        return Ok(None);
    };
    let Some(race) = browse::read_whole(pool, "race", &choice.race).await? else {
        return Ok(None);
    };
    let subrace = match &choice.subrace {
        Some(key) => browse::read_whole(pool, "race", key).await?,
        None => None,
    };
    Ok(Some(LoadedRace {
        race,
        subrace,
        picks: choice.picks.clone(),
    }))
}

fn race_entry(entry: &CompendiumEntry) -> RaceEntry {
    RaceEntry::new(&entry.key, &entry.name, &entry.source, &entry.data)
}

fn grants(entry: &CompendiumEntry) -> Grants {
    proficiencies::race(&entry.key, &entry.data)
}

impl LoadedRace {
    /// The entry whose rules apply: the subrace's includes its race's.
    pub(crate) fn whole(&self) -> &CompendiumEntry {
        self.subrace.as_ref().unwrap_or(&self.race)
    }

    /// The traits it gives at a level.
    pub(crate) fn traits(&self, level: i32) -> Vec<RaceTrait> {
        let subrace = self.subrace.as_ref().map(|s| &s.data);
        race_traits::traits(&self.whole().key, &self.race.data, subrace, level)
    }

    /// Whose trait it is: "Elf", or "Elf (High)" for the subrace's own.
    pub(crate) fn origin(&self, of: &RaceTrait) -> String {
        let race = race_entry(&self.race);
        match &self.subrace {
            Some(subrace) if of.subrace => {
                let subrace = race_entry(subrace);
                format!("{} ({})", race.race_name(), subrace.subrace_name(&race))
            }
            _ => race.race_name().to_owned(),
        }
    }

    /// A trait's text, as an entry with only that part of the race's.
    pub(crate) fn trait_text(&self, of: &RaceTrait) -> CompendiumEntry {
        part_of(self.whole(), &of.name, &of.block)
    }

    /// Fills in the sheet's race, its choices and what it gives.
    pub(crate) fn describe(&self, out: &mut SheetFeatures) {
        let race = race_entry(&self.race);
        let whole = self.whole();
        let info = |entry: &CompendiumEntry, name: &str| SheetClassInfo {
            key: entry.key.clone(),
            name: name.to_owned(),
            source: entry.source.clone(),
            about: (entry.key == whole.key).then(|| SheetFeatureRef {
                kind: "race".to_owned(),
                key: entry.key.clone(),
            }),
        };
        out.race = Some(info(&self.race, race.race_name()));
        out.subrace = self
            .subrace
            .as_ref()
            .map(|s| info(s, race_entry(s).subrace_name(&race)));

        let Grants { fixed, choices } = grants(whole);
        let (picked, _) = proficiencies::assign(&choices, &self.picks);
        add_lines(&mut out.proficiencies, &fixed, race.race_name());
        for (choice, picked) in choices.iter().zip(&picked) {
            add_lines(&mut out.proficiencies, picked, race.race_name());
            out.race_choices.push(wire_choice(choice, picked));
        }
    }
}

/// One named block of an entry, as an entry with only that text.
pub(crate) fn part_of(whole: &CompendiumEntry, name: &str, block: &Value) -> CompendiumEntry {
    let entries = block.get("entries").cloned().unwrap_or_default();
    CompendiumEntry {
        name: name.to_owned(),
        data: serde_json::json!({ "entries": entries }),
        ..whole.clone()
    }
}

/// Adds proficiencies that aren't listed yet. Skills have their own place on the sheet,
/// and feats are among its features.
pub(crate) fn add_lines(lines: &mut Vec<SheetGrantLine>, grants: &[Grant], origin: &str) {
    let listed = |g: &&Grant| !matches!(g.kind, GrantKind::Skill | GrantKind::Feat);
    for grant in grants.iter().filter(listed) {
        let grant = wire_grant(grant);
        if !lines.iter().any(|l| l.grant == grant) {
            lines.push(SheetGrantLine {
                grant,
                origin: origin.to_owned(),
            });
        }
    }
}

pub(crate) fn wire_choice(choice: &GrantChoice, picked: &[Grant]) -> SheetGrantChoice {
    SheetGrantChoice {
        count: u32::try_from(choice.count).unwrap_or(u32::MAX),
        options: choice.options.iter().map(wire_grant).collect(),
        picked: picked.iter().map(wire_grant).collect(),
    }
}

fn wire_grant(grant: &Grant) -> SheetGrant {
    SheetGrant {
        kind: match grant.kind {
            GrantKind::Skill => SheetGrantKind::Skill,
            GrantKind::Armor => SheetGrantKind::Armor,
            GrantKind::Weapon => SheetGrantKind::Weapon,
            GrantKind::Tool => SheetGrantKind::Tool,
            GrantKind::Language => SheetGrantKind::Language,
            GrantKind::Feat => SheetGrantKind::Feat,
        },
        value: grant.value.clone(),
        name: None,
    }
}

pub(crate) fn rules_grant(grant: &SheetGrant) -> Grant {
    let kind = match grant.kind {
        SheetGrantKind::Skill => GrantKind::Skill,
        SheetGrantKind::Armor => GrantKind::Armor,
        SheetGrantKind::Weapon => GrantKind::Weapon,
        SheetGrantKind::Tool => GrantKind::Tool,
        SheetGrantKind::Language => GrantKind::Language,
        SheetGrantKind::Feat => GrantKind::Feat,
    };
    Grant::new(kind, &grant.value)
}

/// The races `viewer` may choose from, with their subraces.
pub async fn options(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
) -> Result<CompendiumRaceList, sqlx::Error> {
    let races = browse::races(pool, campaign, viewer)
        .await?
        .into_iter()
        .map(|group| CompendiumRace {
            subraces: group
                .subraces
                .iter()
                .map(|subrace| CompendiumEntrySummary {
                    level: None,
                    kind: "race".to_owned(),
                    key: subrace.key.clone(),
                    name: subrace.subrace_name(&group.race).to_owned(),
                    source: subrace.source.clone(),
                })
                .collect(),
            name: group.race.race_name().to_owned(),
            key: group.race.key,
            source: group.race.source,
        })
        .collect();
    Ok(CompendiumRaceList { races })
}

/// Reads an entry about to go on the sheet. What's already there stays valid when the GM
/// changes the game's filters.
pub(crate) async fn choose(
    pool: &SqlitePool,
    campaign_id: &str,
    editor: &User,
    all_editions: Option<bool>,
    kind: &str,
    key: &str,
    current: Option<&str>,
) -> Result<CompendiumEntry, SheetError> {
    if current != Some(key) {
        check_visible(pool, campaign_id, editor, all_editions, kind, key).await?;
    }
    browse::read_whole(pool, kind, key)
        .await?
        .ok_or(SheetError::EntryNotFound)
}

/// Picks the race, the subrace and what they let the player choose. The skills they give
/// go on the sheet, and the old race's come off.
pub async fn set(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    request: &SetSheetRaceRequest,
) -> Result<SheetFeatures, SheetError> {
    let stored = sheets::load(pool, campaign_id, document_id, editor).await?;
    if !stored.can_edit {
        return Err(SheetError::Forbidden);
    }
    let old = stored.creature.race;
    let race_key = request.race_key.as_ref().map(|k| k.to_lowercase());
    let subrace_key = request.subrace_key.as_ref().map(|k| k.to_lowercase());
    let asked: Option<Vec<Grant>> = request
        .picks
        .as_ref()
        .map(|picks| picks.iter().map(rules_grant).collect());

    let mut choice = None;
    let mut skills: Vec<Skill> = Vec::new();
    if let Some(race_key) = race_key {
        let all = request.all_editions;
        let old_race = old.as_ref().map(|o| o.race.as_str());
        let old_subrace = old.as_ref().and_then(|o| o.subrace.as_deref());
        let race = choose(pool, campaign_id, editor, all, "race", &race_key, old_race).await?;
        let subrace = match &subrace_key {
            Some(key) => {
                Some(choose(pool, campaign_id, editor, all, "race", key, old_subrace).await?)
            }
            None => None,
        };
        if let Some(subrace) = &subrace
            && !race_entry(subrace).is_subrace_of(&race_entry(&race))
        {
            return Err(SheetError::RaceInvalid);
        }

        let Grants { fixed, choices } = grants(subrace.as_ref().unwrap_or(&race));
        let picks = match asked {
            Some(asked) => {
                if !proficiencies::assign(&choices, &asked).1.is_empty() {
                    return Err(SheetError::RaceInvalid);
                }
                asked
            }
            None if old_race == Some(race_key.as_str()) => {
                let kept = old.map(|o| o.picks).unwrap_or_default();
                proficiencies::assign(&choices, &kept).0.concat()
            }
            None => Vec::new(),
        };
        skills = fixed
            .iter()
            .chain(&picks)
            .filter_map(Grant::as_skill)
            .collect();
        choice = Some(RaceChoice {
            race: race_key,
            subrace: subrace_key,
            picks,
            skills: Vec::new(),
        });
    } else if subrace_key.is_some() || asked.is_some_and(|picks| !picks.is_empty()) {
        return Err(SheetError::RaceInvalid);
    }

    sheets::modify(pool, hub, campaign_id, document_id, editor, |creature| {
        races::apply(creature, choice.clone(), &skills);
        Ok(())
    })
    .await?;
    sheet_features::list(pool, campaign_id, document_id, editor).await
}
