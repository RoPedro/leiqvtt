//! A sheet's background (protocol `sheet_background`, docs/CLASS_SHEETS.md §6.11). As
//! with the race, the sheet stores which one applies, the player's picks and the skills
//! that came from it; everything else is read from the compendium each time.

use std::collections::HashMap;

use leiqvtt_dnd5e::Skill;
use leiqvtt_dnd5e::backgrounds::{self, BackgroundChoice, BackgroundFeature};
use leiqvtt_dnd5e::proficiencies::{self, Grant, GrantKind, Grants};
use leiqvtt_protocol::{
    CompendiumEntry, SetSheetBackgroundRequest, SheetClassInfo, SheetFeatureRef, SheetFeatures,
    SheetGrant, User,
};
use serde_json::Value;
use sqlx::{Row, SqlitePool};

use crate::compendium::browse;
use crate::live::Hub;
use crate::sheet_features;
use crate::sheet_race::{add_lines, choose, part_of, rules_grant, wire_choice};
use crate::sheets::{self, SheetError};

/// A sheet's background, as the compendium has it now.
pub(crate) struct LoadedBackground {
    pub(crate) entry: CompendiumEntry,
    grants: Grants,
    /// What the player picked from each choice.
    picked: Vec<Vec<Grant>>,
    /// Names of the feats it gives or offers, by key.
    feat_names: HashMap<String, String>,
}

/// What a background gives, with the names of its feats.
async fn grants(
    pool: &SqlitePool,
    entry: &CompendiumEntry,
) -> Result<(Grants, HashMap<String, String>), sqlx::Error> {
    let (keys, categories) = proficiencies::background_feats(&entry.data);
    let mut names = HashMap::new();
    let mut by_category: HashMap<String, Vec<String>> = HashMap::new();
    if !keys.is_empty() || !categories.is_empty() {
        let rows = sqlx::query(
            "SELECT key, name, json_extract(data, '$.category') AS category
             FROM compendium_entry
             WHERE kind = 'feat' AND (key IN (SELECT value FROM json_each(?1))
                 OR json_extract(data, '$.category') IN (SELECT value FROM json_each(?2)))
             ORDER BY name COLLATE NOCASE, key",
        )
        .bind(Value::from(keys).to_string())
        .bind(Value::from(categories).to_string())
        .fetch_all(pool)
        .await?;
        for row in &rows {
            let key: String = row.try_get("key")?;
            if let Some(category) = row.try_get::<Option<String>, _>("category")? {
                by_category.entry(category).or_default().push(key.clone());
            }
            names.insert(key, row.try_get("name")?);
        }
    }
    let grants = proficiencies::background(&entry.data, |category| {
        by_category.get(category).cloned().unwrap_or_default()
    });
    Ok((grants, names))
}

/// The sheet's background, or nothing when it has none (or its book was removed).
pub(crate) async fn load(
    pool: &SqlitePool,
    choice: Option<&BackgroundChoice>,
) -> Result<Option<LoadedBackground>, sqlx::Error> {
    let Some(choice) = choice else {
        return Ok(None);
    };
    let Some(entry) = browse::read_whole(pool, "background", &choice.background).await? else {
        return Ok(None);
    };
    let (grants, feat_names) = grants(pool, &entry).await?;
    let (picked, _) = proficiencies::assign(&grants.choices, &choice.picks);
    Ok(Some(LoadedBackground {
        entry,
        grants,
        picked,
        feat_names,
    }))
}

impl LoadedBackground {
    pub(crate) fn features(&self) -> Vec<BackgroundFeature> {
        backgrounds::features(&self.entry.key, &self.entry.data)
    }

    /// The keys of the feats the character has from it.
    pub(crate) fn feats(&self) -> Vec<&str> {
        self.grants
            .fixed
            .iter()
            .chain(self.picked.iter().flatten())
            .filter(|g| g.kind == GrantKind::Feat)
            .map(|g| g.value.as_str())
            .collect()
    }

    /// A feature's text, as an entry with only that part of the background's.
    pub(crate) fn feature_text(&self, of: &BackgroundFeature) -> CompendiumEntry {
        part_of(&self.entry, &of.name, &of.block)
    }

    /// Fills in the sheet's background, its choices and what it gives.
    pub(crate) fn describe(&self, out: &mut SheetFeatures) {
        out.background = Some(SheetClassInfo {
            key: self.entry.key.clone(),
            name: self.entry.name.clone(),
            source: self.entry.source.clone(),
            about: Some(SheetFeatureRef {
                kind: "background".to_owned(),
                key: self.entry.key.clone(),
            }),
        });
        let name_feats = |grants: &mut Vec<SheetGrant>| {
            for grant in grants {
                grant.name = self.feat_names.get(&grant.value).cloned();
            }
        };
        let lines = &mut out.proficiencies;
        add_lines(lines, &self.grants.fixed, &self.entry.name);
        for (choice, picked) in self.grants.choices.iter().zip(&self.picked) {
            add_lines(lines, picked, &self.entry.name);
            let mut choice = wire_choice(choice, picked);
            name_feats(&mut choice.options);
            name_feats(&mut choice.picked);
            out.background_choices.push(choice);
        }
    }
}

/// Picks the background and what it lets the player choose. The skills it gives go on the
/// sheet, and the old one's come off.
pub async fn set(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    request: &SetSheetBackgroundRequest,
) -> Result<SheetFeatures, SheetError> {
    let stored = sheets::load(pool, campaign_id, document_id, editor).await?;
    if !stored.can_edit {
        return Err(SheetError::Forbidden);
    }
    let old = stored.creature.background;
    let asked: Option<Vec<Grant>> = request
        .picks
        .as_ref()
        .map(|picks| picks.iter().map(rules_grant).collect());

    let mut choice = None;
    let mut skills: Vec<Skill> = Vec::new();
    if let Some(key) = request.background_key.as_ref().map(|k| k.to_lowercase()) {
        let current = old.as_ref().map(|o| o.background.as_str());
        let all = request.all_editions;
        let entry = choose(pool, campaign_id, editor, all, "background", &key, current).await?;
        let (Grants { fixed, choices }, _) = grants(pool, &entry).await?;
        let picks = match asked {
            Some(asked) => {
                if !proficiencies::assign(&choices, &asked).1.is_empty() {
                    return Err(SheetError::BackgroundInvalid);
                }
                asked
            }
            None if current == Some(key.as_str()) => {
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
        choice = Some(BackgroundChoice {
            background: key,
            picks,
            skills: Vec::new(),
        });
    } else if asked.is_some_and(|picks| !picks.is_empty()) {
        return Err(SheetError::BackgroundInvalid);
    }

    sheets::modify(pool, hub, campaign_id, document_id, editor, |creature| {
        backgrounds::apply(creature, choice.clone(), &skills);
        Ok(())
    })
    .await?;
    sheet_features::list(pool, campaign_id, document_id, editor).await
}
