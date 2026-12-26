//! A sheet's class and features (protocol `sheet_feature`, docs/CLASS_SHEETS.md §6).
//!
//! The sheet stores which class, subclass and hand-made changes apply; the list is made
//! from the compendium on every read. Choosing a class or adding a feature follows what
//! the game's compendium shows that user. Once it's on the sheet, its owner and the GM may
//! always read it; others who see the sheet get the list, but a text only when their own
//! compendium shows it. Sharing puts the text in the chat message itself, so the
//! compendium stays closed to everyone else (docs/CLASS_SHEETS.md §6.2).

use leiqvtt_dnd5e::backgrounds::BACKGROUND_FEATURE;
use leiqvtt_dnd5e::class_features::{
    self, ClassChoice, Entry, FEATURE_CHOICES_MAX, FeatureAction, FeatureChoice, action_of,
};
use leiqvtt_dnd5e::proficiencies;
use leiqvtt_dnd5e::race_traits::RACE_TRAIT;
use leiqvtt_dnd5e::{Ability, Creature, Proficiency};
use leiqvtt_protocol::{
    ChatBody, CompendiumEntry, RollVisibility, SetSheetClassRequest, SheetClassInfo, SheetFeature,
    SheetFeatureAction, SheetFeatureActionChoice, SheetFeatureGiver, SheetFeatureRef,
    SheetFeatureStatus, SheetFeatureText, SheetFeatures, UpdateSheetFeatureRequest, User, UserRole,
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::compendium::browse::{self, Viewer};
use crate::live::Hub;
use crate::sheet_background::{self, LoadedBackground};
use crate::sheet_race::{self, LoadedRace};
use crate::sheets::{self, SheetError, Stored};

/// Entries that can stand on a sheet as features.
const FEATURE_KINDS: [&str; 6] = [
    "class_feature",
    "subclass_feature",
    "optional_feature",
    "feat",
    RACE_TRAIT,
    BACKGROUND_FEATURE,
];

/// A feature with the keys of the entries that describe it, or the text itself for a
/// race's trait or background's feature, which have no entry of their own.
struct Line {
    feature: SheetFeature,
    parts: Vec<String>,
    text: Option<CompendiumEntry>,
}

/// Everything a sheet's features are made from.
struct Loaded {
    stored: Stored,
    class: Option<CompendiumEntry>,
    subclass: Option<CompendiumEntry>,
    race: Option<LoadedRace>,
    background: Option<LoadedBackground>,
    lines: Vec<Line>,
}

fn entries(entry: Option<&CompendiumEntry>) -> Vec<Entry<'_>> {
    entry
        .and_then(|e| e.included.as_deref())
        .unwrap_or_default()
        .iter()
        .map(|e| Entry {
            kind: &e.kind,
            key: &e.key,
            name: &e.name,
            data: &e.data,
        })
        .collect()
}

async fn load(
    pool: &SqlitePool,
    campaign_id: &str,
    document_id: &str,
    viewer: &User,
) -> Result<Loaded, SheetError> {
    let stored = sheets::load(pool, campaign_id, document_id, viewer).await?;
    let creature = &stored.creature;
    let (mut class, mut subclass) = (None, None);
    if let Some(choice) = &creature.class {
        class = browse::read_whole(pool, "class", &choice.class).await?;
        if let Some(key) = &choice.subclass {
            subclass = browse::read_whole(pool, "subclass", key).await?;
        }
    }
    let (class_entries, subclass_entries) = (entries(class.as_ref()), entries(subclass.as_ref()));
    let level = creature.level.unwrap_or(1);
    let gained = class
        .as_ref()
        .map(|c| {
            class_features::features(
                &c.data,
                &class_entries,
                subclass.as_ref().map(|s| &s.data),
                &subclass_entries,
                level,
            )
        })
        .unwrap_or_default();
    let class_name = class.as_ref().map(|c| c.name.clone()).unwrap_or_default();
    let subclass_name = subclass
        .as_ref()
        .map(|s| s.name.clone())
        .unwrap_or_default();

    let mut lines: Vec<Line> = gained
        .into_iter()
        .map(|f| {
            let choice = choice_for(creature, &f.kind, &f.key);
            let status = match (choice.and_then(|c| c.shown), f.optional) {
                (Some(false), false) => SheetFeatureStatus::Hidden,
                (Some(true), _) | (None, false) => SheetFeatureStatus::Shown,
                (_, true) => SheetFeatureStatus::Optional,
            };
            Line {
                feature: SheetFeature {
                    kind: f.kind,
                    key: f.key,
                    name: f.name,
                    origin: if f.subclass {
                        subclass_name.clone()
                    } else {
                        class_name.clone()
                    },
                    given_by: Some(SheetFeatureGiver::Class),
                    level: Some(f.level),
                    action: wire_action(choice.and_then(|c| c.action).or(f.action)),
                    status,
                    added: false,
                },
                parts: f.parts,
                text: None,
            }
        })
        .collect();

    let background = sheet_background::load(pool, creature.background.as_ref()).await?;
    let given_feats: Vec<&str> = background
        .as_ref()
        .map(LoadedBackground::feats)
        .unwrap_or_default();
    for choice in &creature.feature_choices {
        if choice.shown != Some(true)
            || choice.kind == RACE_TRAIT
            || choice.kind == BACKGROUND_FEATURE
            || choice.kind == "feat" && given_feats.contains(&choice.key.as_str())
            || class_features::belongs(&choice.kind, &choice.key, &class_entries, &subclass_entries)
        {
            continue;
        }
        // Its book may have been removed from the compendium: then there's no line.
        let Some(entry) = browse::read_whole(pool, &choice.kind, &choice.key).await? else {
            continue;
        };
        lines.push(Line {
            feature: SheetFeature {
                origin: entry
                    .data
                    .get("className")
                    .and_then(Value::as_str)
                    .unwrap_or(&entry.source_name)
                    .to_owned(),
                given_by: None,
                level: entry
                    .data
                    .get("level")
                    .and_then(Value::as_i64)
                    .and_then(|l| i32::try_from(l).ok()),
                action: wire_action(choice.action.or_else(|| action_of(&entry.key, &entry.data))),
                status: SheetFeatureStatus::Shown,
                added: true,
                kind: entry.kind,
                name: entry.name,
                key: entry.key.clone(),
            },
            parts: vec![entry.key],
            text: None,
        });
    }
    drop((class_entries, subclass_entries));
    let race = sheet_race::load(pool, creature).await?;
    for (race, given) in race
        .iter()
        .flat_map(|race| race.traits(level).into_iter().map(move |t| (race, t)))
    {
        let choice = choice_for(creature, RACE_TRAIT, &given.key);
        lines.push(Line {
            feature: SheetFeature {
                kind: RACE_TRAIT.to_owned(),
                origin: race.origin(&given),
                given_by: Some(SheetFeatureGiver::Race),
                level: Some(given.level),
                action: wire_action(choice.and_then(|c| c.action).or(given.action)),
                status: given_status(choice),
                added: false,
                key: given.key.clone(),
                name: given.name.clone(),
            },
            parts: Vec::new(),
            text: Some(race.trait_text(&given)),
        });
    }
    if let Some(background) = &background {
        let mut give = |kind: &str, key: &str, name: &str, action, text| {
            let choice = choice_for(creature, kind, key);
            lines.push(Line {
                feature: SheetFeature {
                    kind: kind.to_owned(),
                    key: key.to_owned(),
                    name: name.to_owned(),
                    origin: background.entry.name.clone(),
                    given_by: Some(SheetFeatureGiver::Background),
                    level: None,
                    action: wire_action(choice.and_then(|c| c.action).or(action)),
                    status: given_status(choice),
                    added: false,
                },
                parts: Vec::new(),
                text: Some(text),
            });
        };
        for given in background.features() {
            let text = background.feature_text(&given);
            give(
                BACKGROUND_FEATURE,
                &given.key,
                &given.name,
                given.action,
                text,
            );
        }
        for key in given_feats {
            if let Some(feat) = browse::read_whole(pool, "feat", key).await? {
                let action = action_of(&feat.key, &feat.data);
                give("feat", key, &feat.name.clone(), action, feat);
            }
        }
    }
    Ok(Loaded {
        stored,
        class,
        subclass,
        race,
        background,
        lines,
    })
}

/// Whether a trait, feature or feat that came with the race or background is hidden.
fn given_status(choice: Option<&FeatureChoice>) -> SheetFeatureStatus {
    if choice.and_then(|c| c.shown) == Some(false) {
        SheetFeatureStatus::Hidden
    } else {
        SheetFeatureStatus::Shown
    }
}

fn choice_for<'a>(creature: &'a Creature, kind: &str, key: &str) -> Option<&'a FeatureChoice> {
    creature
        .feature_choices
        .iter()
        .find(|c| c.kind == kind && c.key == key)
}

fn wire_action(action: Option<FeatureAction>) -> Option<SheetFeatureAction> {
    match action? {
        FeatureAction::None => None,
        FeatureAction::Action => Some(SheetFeatureAction::Action),
        FeatureAction::Bonus => Some(SheetFeatureAction::Bonus),
        FeatureAction::Reaction => Some(SheetFeatureAction::Reaction),
    }
}

fn to_wire(loaded: Loaded) -> SheetFeatures {
    let info = |entry: &CompendiumEntry, about: Option<String>| SheetClassInfo {
        key: entry.key.clone(),
        name: entry.name.clone(),
        source: entry.source.clone(),
        about: about.map(|key| SheetFeatureRef {
            kind: "subclass_feature".to_owned(),
            key,
        }),
    };
    let class = loaded.class.as_ref();
    let mut out = SheetFeatures {
        document_id: loaded.stored.document_id,
        level: loaded.stored.creature.level.unwrap_or(1),
        class: class.map(|c| info(c, None)),
        subclass: loaded
            .subclass
            .as_ref()
            .map(|s| info(s, class_features::subclass_intro(&s.data))),
        subclass_level: class.and_then(|c| class_features::subclass_level(&c.data)),
        hit_die: class
            .and_then(|c| c.data.get("hd")?.get("faces")?.as_i64())
            .and_then(|f| i32::try_from(f).ok()),
        race: None,
        subrace: None,
        race_choices: Vec::new(),
        background: None,
        background_choices: Vec::new(),
        proficiencies: Vec::new(),
        features: loaded.lines.into_iter().map(|l| l.feature).collect(),
    };
    if let Some(race) = &loaded.race {
        race.describe(&mut out);
    }
    if let Some(background) = &loaded.background {
        background.describe(&mut out);
    }
    if let Some(class) = class {
        let grants = proficiencies::class(&class.data);
        sheet_race::add_lines(&mut out.proficiencies, &grants, &class.name);
    }
    out
}

/// The sheet's class and features, as `viewer` sees them.
pub async fn list(
    pool: &SqlitePool,
    campaign_id: &str,
    document_id: &str,
    viewer: &User,
) -> Result<SheetFeatures, SheetError> {
    Ok(to_wire(load(pool, campaign_id, document_id, viewer).await?))
}

/// Whether `user`'s compendium shows an entry, checked before it goes on a sheet.
pub(crate) async fn check_visible(
    pool: &SqlitePool,
    campaign_id: &str,
    user: &User,
    all_editions: Option<bool>,
    kind: &str,
    key: &str,
) -> Result<(), SheetError> {
    let campaign = crate::campaigns::get(pool, campaign_id)
        .await
        .map_err(|_| SheetError::EntryNotFound)?;
    let viewer = Viewer {
        is_gm: user.role == UserRole::Admin,
        all_editions: all_editions.unwrap_or(false),
    };
    if browse::may_read(pool, &campaign, viewer, kind, key).await? {
        Ok(())
    } else {
        Err(SheetError::EntryNotFound)
    }
}

fn save_abilities(class: Option<&CompendiumEntry>) -> Vec<Ability> {
    class
        .and_then(|c| c.data.get("proficiency")?.as_array())
        .into_iter()
        .flatten()
        .filter_map(|a| serde_json::from_value(a.clone()).ok())
        .collect()
}

fn casting_ability(class: Option<&CompendiumEntry>) -> Option<Ability> {
    serde_json::from_value(class?.data.get("spellcastingAbility")?.clone()).ok()
}

/// Picks the class and subclass. A new class brings its saving throw proficiencies and
/// spellcasting ability, and takes back what the old one brought.
pub async fn set_class(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    request: &SetSheetClassRequest,
) -> Result<SheetFeatures, SheetError> {
    let stored = sheets::load(pool, campaign_id, document_id, editor).await?;
    if !stored.can_edit {
        return Err(SheetError::Forbidden);
    }
    let old = stored.creature.class;
    let choice = request.class_key.as_ref().map(|class| ClassChoice {
        class: class.to_lowercase(),
        subclass: request.subclass_key.as_ref().map(|s| s.to_lowercase()),
    });
    if choice.is_none() && request.subclass_key.is_some() {
        return Err(SheetError::ClassInvalid);
    }

    let mut class = None;
    if let Some(choice) = &choice {
        // What's already on the sheet stays valid when the GM changes the game's filters.
        if old.as_ref().map(|o| &o.class) != Some(&choice.class) {
            let all = request.all_editions;
            check_visible(pool, campaign_id, editor, all, "class", &choice.class).await?;
        }
        let entry = browse::read_whole(pool, "class", &choice.class)
            .await?
            .ok_or(SheetError::EntryNotFound)?;
        if let Some(key) = &choice.subclass {
            if old.as_ref().and_then(|o| o.subclass.as_ref()) != Some(key) {
                let all = request.all_editions;
                check_visible(pool, campaign_id, editor, all, "subclass", key).await?;
            }
            let subclass = browse::read_whole(pool, "subclass", key)
                .await?
                .ok_or(SheetError::EntryNotFound)?;
            let same = |field: &str, value: &str| {
                subclass
                    .data
                    .get(field)
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("PHB")
                    .eq_ignore_ascii_case(value)
            };
            if !same("className", &entry.name) || !same("classSource", &entry.source) {
                return Err(SheetError::ClassInvalid);
            }
        }
        class = Some(entry);
    }
    let old_class = match &old {
        Some(old) => browse::read_whole(pool, "class", &old.class).await?,
        None => None,
    };

    let class_changed = old.as_ref().map(|o| &o.class) != choice.as_ref().map(|c| &c.class);
    let subclass_changed = old.as_ref().and_then(|o| o.subclass.as_ref())
        != choice.as_ref().and_then(|c| c.subclass.as_ref());
    sheets::modify(pool, hub, campaign_id, document_id, editor, |creature| {
        if class_changed {
            for ability in save_abilities(old_class.as_ref()) {
                creature.save_proficiencies.remove(&ability);
            }
            for ability in save_abilities(class.as_ref()) {
                sheets::set_or_clear(
                    &mut creature.save_proficiencies,
                    ability,
                    Proficiency::Proficient,
                );
            }
            if creature.spellcasting_ability.is_none()
                || creature.spellcasting_ability == casting_ability(old_class.as_ref())
            {
                creature.spellcasting_ability = casting_ability(class.as_ref());
            }
        }
        // Changes made to the old class's features don't carry over to the new one.
        creature.feature_choices.retain(|c| {
            !(class_changed && c.kind == "class_feature"
                || (class_changed || subclass_changed) && c.kind == "subclass_feature")
        });
        creature.class = choice.clone();
        Ok(())
    })
    .await?;
    list(pool, campaign_id, document_id, editor).await
}

/// Hides, brings back, adds or relabels one feature.
pub async fn update(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    request: &UpdateSheetFeatureRequest,
) -> Result<SheetFeatures, SheetError> {
    let loaded = load(pool, campaign_id, document_id, editor).await?;
    if !loaded.stored.can_edit {
        return Err(SheetError::Forbidden);
    }
    let (kind, key) = (request.kind.as_str(), request.key.to_lowercase());
    if !FEATURE_KINDS.contains(&kind) {
        return Err(SheetError::FeatureInvalid);
    }
    let line = loaded
        .lines
        .iter()
        .find(|l| l.feature.kind == kind && l.feature.key == key);
    if line.is_none() {
        // These come only with their race or background.
        if request.shown != Some(true) || matches!(kind, RACE_TRAIT | BACKGROUND_FEATURE) {
            return Err(SheetError::FeatureNotFound);
        }
        check_visible(pool, campaign_id, editor, request.all_editions, kind, &key).await?;
    }
    let removed = request.shown == Some(false) && line.is_some_and(|l| l.feature.added);

    sheets::modify(pool, hub, campaign_id, document_id, editor, |creature| {
        let choices = &mut creature.feature_choices;
        let position = choices.iter().position(|c| c.kind == kind && c.key == key);
        let mut choice = match position {
            Some(i) => choices.remove(i),
            None => FeatureChoice {
                kind: kind.to_owned(),
                key: key.clone(),
                shown: None,
                action: None,
            },
        };
        if removed {
            return Ok(());
        }
        if request.shown.is_some() {
            choice.shown = request.shown;
        }
        match request.action {
            None => {}
            Some(SheetFeatureActionChoice::Auto) => choice.action = None,
            Some(SheetFeatureActionChoice::None) => choice.action = Some(FeatureAction::None),
            Some(SheetFeatureActionChoice::Action) => choice.action = Some(FeatureAction::Action),
            Some(SheetFeatureActionChoice::Bonus) => choice.action = Some(FeatureAction::Bonus),
            Some(SheetFeatureActionChoice::Reaction) => {
                choice.action = Some(FeatureAction::Reaction);
            }
        }
        if choice.shown.is_none() && choice.action.is_none() {
            return Ok(());
        }
        if choices.len() >= FEATURE_CHOICES_MAX {
            return Err(SheetError::FeatureInvalid);
        }
        // Back in its place, so relabelling a feature doesn't move it down the list.
        choices.insert(position.unwrap_or(choices.len()), choice);
        Ok(())
    })
    .await?;
    list(pool, campaign_id, document_id, editor).await
}

/// A feature on the sheet with its full text, or the subclass's, race's or background's
/// description.
pub async fn text(
    pool: &SqlitePool,
    campaign_id: &str,
    document_id: &str,
    viewer: &User,
    wanted: &SheetFeatureRef,
    all_editions: Option<bool>,
) -> Result<SheetFeatureText, SheetError> {
    let loaded = load(pool, campaign_id, document_id, viewer).await?;
    let can_edit = loaded.stored.can_edit;
    let text = text_of(pool, loaded, wanted).await?;
    if !can_edit {
        for part in &text.parts {
            check_visible(
                pool,
                campaign_id,
                viewer,
                all_editions,
                &part.kind,
                &part.key,
            )
            .await?;
        }
    }
    Ok(text)
}

async fn text_of(
    pool: &SqlitePool,
    loaded: Loaded,
    wanted: &SheetFeatureRef,
) -> Result<SheetFeatureText, SheetError> {
    let key = wanted.key.to_lowercase();
    let line = loaded
        .lines
        .into_iter()
        .find(|l| l.feature.kind == wanted.kind && l.feature.key == key)
        .or_else(|| {
            let subclass = loaded.subclass.as_ref()?;
            let intro = class_features::subclass_intro(&subclass.data)?;
            (wanted.kind == "subclass_feature" && intro == key).then(|| Line {
                feature: SheetFeature {
                    kind: wanted.kind.clone(),
                    key: key.clone(),
                    name: subclass.name.clone(),
                    origin: loaded
                        .class
                        .as_ref()
                        .map(|c| c.name.clone())
                        .unwrap_or_default(),
                    given_by: Some(SheetFeatureGiver::Class),
                    level: None,
                    action: None,
                    status: SheetFeatureStatus::Shown,
                    added: false,
                },
                parts: vec![key.clone()],
                text: None,
            })
        })
        .or_else(|| {
            let race = loaded.race.as_ref().map(LoadedRace::whole);
            let background = loaded.background.as_ref().map(|b| &b.entry);
            let (entry, giver) = match wanted.kind.as_str() {
                "race" => (race?, SheetFeatureGiver::Race),
                "background" => (background?, SheetFeatureGiver::Background),
                _ => return None,
            };
            (entry.key == key).then(|| Line {
                feature: SheetFeature {
                    kind: entry.kind.clone(),
                    key: key.clone(),
                    name: entry.name.clone(),
                    origin: entry.source_name.clone(),
                    given_by: Some(giver),
                    level: None,
                    action: None,
                    status: SheetFeatureStatus::Shown,
                    added: false,
                },
                parts: vec![key.clone()],
                text: None,
            })
        })
        .ok_or(SheetError::FeatureNotFound)?;
    let mut parts: Vec<_> = line.text.into_iter().collect();
    for part in &line.parts {
        parts.extend(browse::read_whole(pool, &line.feature.kind, part).await?);
    }
    Ok(SheetFeatureText {
        document_id: loaded.stored.document_id,
        sheet_name: loaded.stored.name,
        feature: line.feature,
        parts,
    })
}

/// Posts a feature with its text to the chat, for everyone in the game.
pub async fn share(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    sharer: &User,
    wanted: &SheetFeatureRef,
) -> Result<SheetFeatureText, SheetError> {
    let loaded = load(pool, campaign_id, document_id, sharer).await?;
    if !loaded.stored.can_edit {
        return Err(SheetError::Forbidden);
    }
    let shared = text_of(pool, loaded, wanted).await?;
    crate::chat::post(
        pool,
        hub,
        campaign_id,
        sharer,
        ChatBody::SheetFeature {
            shared: shared.clone(),
        },
        RollVisibility::Public,
    )
    .await?;
    Ok(shared)
}
