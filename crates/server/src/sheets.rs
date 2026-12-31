//! Character sheets (protocol `sheet` module, docs/TODO.md §6).
//!
//! The sheet's definition is stored in `actors.definition` as a rules-crate
//! [`Creature`]; every number the API returns is computed by `leiqvtt_dnd5e`, so all
//! sheet front ends agree. Access follows the sheet's document: who may see the document
//! may see the sheet; its owner and the GM may edit it and roll from it.

use leiqvtt_dnd5e::death_saves::DEATH_SAVES_MAX;
use leiqvtt_dnd5e::{
    Ability, Creature, Overrides, Proficiency, ProficiencyTarget, Skill, check_bonus, derive,
};
use leiqvtt_protocol::{
    ABILITY_SCORE_MAX, ABILITY_SCORE_MIN, ActorKind, CHARACTER_LEVEL_MAX, RollLabel, RollRequest,
    RollResult, Sheet, SheetAbility, SheetAbilityValue, SheetAlignment, SheetCheck,
    SheetProficiency, SheetRollRequest, SheetSkill, SheetSkillValue, UpdateSheetRequest, User,
    UserRole,
};
use sqlx::{Row, SqlitePool};

use crate::documents::{self, DocumentError};
use crate::live::{Hub, LiveEvent};
use crate::rolls::{self, RollError};
use crate::sheet_hit_points;

/// Why a sheet request was refused. Each maps to a stable API error code.
#[derive(Debug, thiserror::Error)]
pub enum SheetError {
    #[error("this document has no sheet")]
    NotFound,
    #[error("only the sheet's owner and the GM may do that")]
    Forbidden,
    #[error(
        "ability scores go from {ABILITY_SCORE_MIN} to {ABILITY_SCORE_MAX}, levels from 1 to {CHARACTER_LEVEL_MAX}, death saves from 0 to {DEATH_SAVES_MAX}"
    )]
    ValueInvalid,
    #[error(transparent)]
    HitPoints(#[from] leiqvtt_dnd5e::hit_points::HitPointsError),
    #[error("the sheet changed too many times at once; try again")]
    Busy,
    #[error("this sheet has no such attack or spell")]
    ActionNotFound,
    #[error("{0}")]
    ActionInvalid(#[from] leiqvtt_dnd5e::actions::ActionError),
    #[error(
        "a sheet holds at most {} attacks and spells",
        leiqvtt_dnd5e::actions::ACTIONS_MAX
    )]
    TooManyActions,
    #[error("that roll isn't an attack of this action")]
    RollNotFound,
    #[error("no such compendium entry in this game")]
    EntryNotFound,
    #[error("only weapons and spells can be added as attacks or spells")]
    NotActionable,
    #[error("this sheet has no such feature")]
    FeatureNotFound,
    #[error("that isn't a class, or the subclass belongs to another class")]
    ClassInvalid,
    #[error("that subrace belongs to another race, or the race doesn't offer that choice")]
    RaceInvalid,
    #[error("the background doesn't offer that choice")]
    BackgroundInvalid,
    #[error("that kind of entry isn't a feature, or the sheet has too many feature changes")]
    FeatureInvalid,
    #[error(transparent)]
    Chat(#[from] crate::chat::ChatError),
    #[error(transparent)]
    Document(#[from] DocumentError),
    #[error(transparent)]
    Roll(#[from] RollError),
    #[error("stored sheet is unreadable: {0}")]
    Corrupt(#[from] serde_json::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl SheetError {
    pub fn code(&self) -> &'static str {
        match self {
            SheetError::NotFound => "sheet_not_found",
            SheetError::Forbidden => "forbidden",
            SheetError::ValueInvalid => "sheet_value_invalid",
            SheetError::HitPoints(_) => "sheet_hit_points_invalid",
            SheetError::Busy => "sheet_busy",
            SheetError::ActionNotFound => "sheet_action_not_found",
            SheetError::ActionInvalid(leiqvtt_dnd5e::actions::ActionError::SlotLevel) => {
                "sheet_slot_level_invalid"
            }
            SheetError::ActionInvalid(_) | SheetError::TooManyActions => "sheet_action_invalid",
            SheetError::RollNotFound => "sheet_roll_not_found",
            SheetError::EntryNotFound => "compendium_entry_not_found",
            SheetError::NotActionable => "compendium_entry_not_actionable",
            SheetError::FeatureNotFound => "sheet_feature_not_found",
            SheetError::ClassInvalid => "sheet_class_invalid",
            SheetError::RaceInvalid => "sheet_race_invalid",
            SheetError::BackgroundInvalid => "sheet_background_invalid",
            SheetError::FeatureInvalid => "sheet_feature_invalid",
            SheetError::Chat(e) => e.code(),
            SheetError::Document(e) => e.code(),
            SheetError::Roll(e) => e.code(),
            SheetError::Corrupt(_) | SheetError::Database(_) => "internal",
        }
    }
}

/// How many times an edit is retried when someone else changed the sheet in between.
const UPDATE_ATTEMPTS: usize = 5;

/// The sheet behind a document, as stored.
pub(crate) struct Stored {
    pub(crate) document_id: String,
    pub(crate) actor_id: String,
    pub(crate) kind: ActorKind,
    pub(crate) name: String,
    pub(crate) can_edit: bool,
    pub(crate) creature: Creature,
    /// The hit die of its class.
    pub(crate) hit_die: Option<i32>,
    pub(crate) version: i64,
}

pub(crate) async fn load(
    pool: &SqlitePool,
    campaign_id: &str,
    document_id: &str,
    viewer: &User,
) -> Result<Stored, SheetError> {
    let document = documents::get(pool, campaign_id, document_id, viewer).await?;
    let actor_id = document.actor_id.ok_or(SheetError::NotFound)?;
    let row = sqlx::query(
        "SELECT kind, definition, sheet_version FROM actors WHERE id = ? AND campaign_id = ?",
    )
    .bind(&actor_id)
    .bind(campaign_id)
    .fetch_optional(pool)
    .await?
    .ok_or(SheetError::NotFound)?;
    let kind: String = row.try_get("kind")?;
    let definition: Option<String> = row.try_get("definition")?;
    let name = document.summary.title;
    let creature = match definition {
        Some(json) => serde_json::from_str(&json)?,
        None => Creature::character(&name),
    };
    let hit_die = sheet_hit_points::hit_die(pool, &creature).await?;
    let can_edit = viewer.role == UserRole::Admin
        || document.summary.owner_id.as_deref() == Some(viewer.id.as_str());
    Ok(Stored {
        document_id: document.summary.id,
        actor_id,
        kind: if kind == "npc" {
            ActorKind::Npc
        } else {
            ActorKind::Pc
        },
        name,
        can_edit,
        creature,
        hit_die,
        version: row.try_get("sheet_version")?,
    })
}

/// The sheet as `viewer` sees it.
pub async fn get(
    pool: &SqlitePool,
    campaign_id: &str,
    document_id: &str,
    viewer: &User,
) -> Result<Sheet, SheetError> {
    Ok(to_wire(load(pool, campaign_id, document_id, viewer).await?))
}

/// Applies only the changes sent. Retries when another edit landed in between, so each
/// edit is applied to the latest sheet.
pub async fn update(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    request: &UpdateSheetRequest,
) -> Result<Sheet, SheetError> {
    validate(request)?;
    let change = |creature: &mut Creature, hit_die| {
        apply(creature, request);
        Ok(sheet_hit_points::apply(creature, hit_die, request)?)
    };
    modify_with_hit_die(pool, hub, campaign_id, document_id, editor, change).await
}

/// Changes the stored sheet with `change`, as its owner or the GM. Retries on the latest
/// sheet when another edit landed in between, then tells open sheets it changed.
pub(crate) async fn modify(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    change: impl Fn(&mut Creature) -> Result<(), SheetError>,
) -> Result<Sheet, SheetError> {
    let change = |creature: &mut Creature, _| change(creature);
    modify_with_hit_die(pool, hub, campaign_id, document_id, editor, change).await
}

/// [`modify`] for changes that depend on the class's hit die, too.
async fn modify_with_hit_die(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    change: impl Fn(&mut Creature, Option<i32>) -> Result<(), SheetError>,
) -> Result<Sheet, SheetError> {
    for _ in 0..UPDATE_ATTEMPTS {
        let mut stored = load(pool, campaign_id, document_id, editor).await?;
        if !stored.can_edit {
            return Err(SheetError::Forbidden);
        }
        change(&mut stored.creature, stored.hit_die)?;
        let changed = sqlx::query(
            "UPDATE actors SET definition = ?, sheet_version = sheet_version + 1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ? AND sheet_version = ?",
        )
        .bind(serde_json::to_string(&stored.creature)?)
        .bind(&stored.actor_id)
        .bind(stored.version)
        .execute(pool)
        .await?
        .rows_affected();
        if changed == 1 {
            stored.version += 1;
            // The change may have been another class.
            stored.hit_die = sheet_hit_points::hit_die(pool, &stored.creature).await?;
            hub.publish(
                campaign_id,
                LiveEvent::SheetChanged {
                    document_id: stored.document_id.clone(),
                },
            );
            return Ok(to_wire(stored));
        }
    }
    Err(SheetError::Busy)
}

/// Rolls a check from the sheet: the bonus comes from the sheet, and the roll goes to the
/// chat with a label saying what it was for. A death save is also counted on the sheet.
pub async fn roll(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    roller: &User,
    request: &SheetRollRequest,
) -> Result<RollResult, SheetError> {
    let stored = load(pool, campaign_id, document_id, roller).await?;
    if !stored.can_edit {
        return Err(SheetError::Forbidden);
    }
    let bonus = check_value(&stored.creature, request.check);
    let label = RollLabel {
        document_id: stored.document_id,
        sheet_name: stored.name,
        check: request.check,
    };
    let dice = RollRequest {
        count: 1,
        sides: 20,
        modifier: Some(bonus),
        visibility: request.visibility,
    };
    let result = rolls::roll_labeled(pool, hub, campaign_id, roller, &dice, Some(label)).await?;
    if request.check == SheetCheck::DeathSave {
        modify(pool, hub, campaign_id, document_id, roller, |creature| {
            result
                .dice
                .iter()
                .for_each(|&d| creature.death_saves.record(d));
            Ok(())
        })
        .await?;
    }
    Ok(result)
}

fn validate(request: &UpdateSheetRequest) -> Result<(), SheetError> {
    let level_ok = request
        .level
        .is_none_or(|l| (1..=CHARACTER_LEVEL_MAX).contains(&l));
    let scores_ok = request
        .abilities
        .iter()
        .all(|c| (ABILITY_SCORE_MIN..=ABILITY_SCORE_MAX).contains(&c.score));
    let saves_ok = request.death_saves.is_none_or(|c| {
        [c.successes, c.failures]
            .into_iter()
            .flatten()
            .all(|count| (0..=DEATH_SAVES_MAX).contains(&count))
    });
    if level_ok && scores_ok && saves_ok {
        Ok(())
    } else {
        Err(SheetError::ValueInvalid)
    }
}

fn apply(creature: &mut Creature, request: &UpdateSheetRequest) {
    if let Some(level) = request.level {
        creature.level = Some(level);
    }
    if let Some(chosen) = request.alignment {
        let codes = alignment_codes(chosen);
        creature.alignment = codes.iter().map(|&c| c.to_owned()).collect();
        creature.alignment_note = None;
    }
    for change in &request.abilities {
        creature
            .abilities
            .set(ability(change.ability), change.score);
    }
    for change in &request.save_proficiencies {
        set_or_clear(
            &mut creature.save_proficiencies,
            ability(change.ability),
            proficiency(change.proficiency),
        );
    }
    for change in &request.skill_proficiencies {
        set_or_clear(
            &mut creature.skill_proficiencies,
            skill(change.skill),
            proficiency(change.proficiency),
        );
    }
    if let Some(a) = request.spellcasting_ability {
        creature.spellcasting_ability = Some(ability(a));
    }
    if let Some(auto) = request.auto_damage {
        creature.auto_damage = auto;
    }
    if let Some(change) = request.death_saves {
        let saves = &mut creature.death_saves;
        saves.successes = change.successes.unwrap_or(saves.successes);
        saves.failures = change.failures.unwrap_or(saves.failures);
    }
}

/// Stores a proficiency, or removes the entry for "none" so the stored sheet stays small.
pub(crate) fn set_or_clear<K: Ord>(
    map: &mut std::collections::BTreeMap<K, Proficiency>,
    key: K,
    value: Proficiency,
) {
    if value == Proficiency::None {
        map.remove(&key);
    } else {
        map.insert(key, value);
    }
}

/// The bonus added to the d20 for a check.
fn check_value(creature: &Creature, check: SheetCheck) -> i32 {
    let pb = derive(creature, &Overrides::default())
        .proficiency_bonus
        .value;
    match check {
        SheetCheck::DeathSave => 0,
        SheetCheck::Ability(a) => creature.abilities.modifier(ability(a)),
        SheetCheck::Save(a) => check_bonus(creature, ProficiencyTarget::Save(ability(a)), pb),
        SheetCheck::Skill(s) => check_bonus(creature, ProficiencyTarget::Skill(skill(s)), pb),
    }
}

pub(crate) fn to_wire(stored: Stored) -> Sheet {
    let derived = derive(&stored.creature, &Overrides::default());
    let abilities = SHEET_ABILITIES
        .into_iter()
        .map(|a| {
            let rules = ability(a);
            let save = &derived.saves[&rules];
            let values = &derived.abilities[&rules];
            SheetAbilityValue {
                ability: a,
                score: values.score,
                modifier: values.modifier,
                save_bonus: save.bonus.value,
                save_proficiency: save
                    .proficiency
                    .map_or(SheetProficiency::None, wire_proficiency),
            }
        })
        .collect();
    let skills = SHEET_SKILLS
        .into_iter()
        .map(|s| {
            let rules = skill(s);
            let value = &derived.skills[&rules];
            SheetSkillValue {
                skill: s,
                ability: wire_ability(rules.ability()),
                bonus: value.bonus.value,
                proficiency: value
                    .proficiency
                    .map_or(SheetProficiency::None, wire_proficiency),
            }
        })
        .collect();
    Sheet {
        hit_points: sheet_hit_points::to_wire(&stored),
        death_saves: sheet_hit_points::death_saves_to_wire(&stored),
        document_id: stored.document_id,
        version: stored.version,
        actor_id: stored.actor_id,
        kind: stored.kind,
        name: stored.name,
        can_edit: stored.can_edit,
        level: stored.creature.level.unwrap_or(1),
        alignment: wire_alignment(&stored.creature.alignment),
        proficiency_bonus: derived.proficiency_bonus.value,
        abilities,
        skills,
        passive_perception: derived.passive_perception.value,
        passive_insight: derived.passive_insight,
        initiative: derived.initiative.bonus.value,
        spellcasting_ability: stored.creature.spellcasting_ability.map(wire_ability),
        spell_save_dc: leiqvtt_dnd5e::actions::spell_save_dc(&stored.creature),
        spell_attack_bonus: leiqvtt_dnd5e::actions::spell_attack_bonus(&stored.creature),
        actions: stored
            .creature
            .actions
            .iter()
            .map(|a| crate::sheet_actions::wire_action(&stored.creature, a))
            .collect(),
        auto_damage: stored.creature.auto_damage,
    }
}

// Wire codes and rules-crate codes are the same words; these keep the two apart in the
// type system (the protocol crate doesn't depend on the rules crate).

const SHEET_ABILITIES: [SheetAbility; 6] = [
    SheetAbility::Str,
    SheetAbility::Dex,
    SheetAbility::Con,
    SheetAbility::Int,
    SheetAbility::Wis,
    SheetAbility::Cha,
];

const ALIGNMENTS: [SheetAlignment; 9] = [
    SheetAlignment::LawfulGood,
    SheetAlignment::NeutralGood,
    SheetAlignment::ChaoticGood,
    SheetAlignment::LawfulNeutral,
    SheetAlignment::Neutral,
    SheetAlignment::ChaoticNeutral,
    SheetAlignment::LawfulEvil,
    SheetAlignment::NeutralEvil,
    SheetAlignment::ChaoticEvil,
];

/// An alignment in the codes a [`Creature`] stores.
fn alignment_codes(alignment: SheetAlignment) -> &'static [&'static str] {
    match alignment {
        SheetAlignment::None => &[],
        SheetAlignment::LawfulGood => &["L", "G"],
        SheetAlignment::NeutralGood => &["N", "G"],
        SheetAlignment::ChaoticGood => &["C", "G"],
        SheetAlignment::LawfulNeutral => &["L", "N"],
        SheetAlignment::Neutral => &["N"],
        SheetAlignment::ChaoticNeutral => &["C", "N"],
        SheetAlignment::LawfulEvil => &["L", "E"],
        SheetAlignment::NeutralEvil => &["N", "E"],
        SheetAlignment::ChaoticEvil => &["C", "E"],
    }
}

/// Anything but one of the nine (a stat block's "any evil") counts as not chosen.
fn wire_alignment(codes: &[String]) -> SheetAlignment {
    ALIGNMENTS
        .into_iter()
        .find(|a| alignment_codes(*a) == codes)
        .unwrap_or_default()
}

const SHEET_SKILLS: [SheetSkill; 18] = [
    SheetSkill::Acrobatics,
    SheetSkill::AnimalHandling,
    SheetSkill::Arcana,
    SheetSkill::Athletics,
    SheetSkill::Deception,
    SheetSkill::History,
    SheetSkill::Insight,
    SheetSkill::Intimidation,
    SheetSkill::Investigation,
    SheetSkill::Medicine,
    SheetSkill::Nature,
    SheetSkill::Perception,
    SheetSkill::Performance,
    SheetSkill::Persuasion,
    SheetSkill::Religion,
    SheetSkill::SleightOfHand,
    SheetSkill::Stealth,
    SheetSkill::Survival,
];

pub(crate) fn ability(a: SheetAbility) -> Ability {
    match a {
        SheetAbility::Str => Ability::Str,
        SheetAbility::Dex => Ability::Dex,
        SheetAbility::Con => Ability::Con,
        SheetAbility::Int => Ability::Int,
        SheetAbility::Wis => Ability::Wis,
        SheetAbility::Cha => Ability::Cha,
    }
}

pub(crate) fn wire_ability(a: Ability) -> SheetAbility {
    match a {
        Ability::Str => SheetAbility::Str,
        Ability::Dex => SheetAbility::Dex,
        Ability::Con => SheetAbility::Con,
        Ability::Int => SheetAbility::Int,
        Ability::Wis => SheetAbility::Wis,
        Ability::Cha => SheetAbility::Cha,
    }
}

fn skill(s: SheetSkill) -> Skill {
    match s {
        SheetSkill::Acrobatics => Skill::Acrobatics,
        SheetSkill::AnimalHandling => Skill::AnimalHandling,
        SheetSkill::Arcana => Skill::Arcana,
        SheetSkill::Athletics => Skill::Athletics,
        SheetSkill::Deception => Skill::Deception,
        SheetSkill::History => Skill::History,
        SheetSkill::Insight => Skill::Insight,
        SheetSkill::Intimidation => Skill::Intimidation,
        SheetSkill::Investigation => Skill::Investigation,
        SheetSkill::Medicine => Skill::Medicine,
        SheetSkill::Nature => Skill::Nature,
        SheetSkill::Perception => Skill::Perception,
        SheetSkill::Performance => Skill::Performance,
        SheetSkill::Persuasion => Skill::Persuasion,
        SheetSkill::Religion => Skill::Religion,
        SheetSkill::SleightOfHand => Skill::SleightOfHand,
        SheetSkill::Stealth => Skill::Stealth,
        SheetSkill::Survival => Skill::Survival,
    }
}

fn proficiency(p: SheetProficiency) -> Proficiency {
    match p {
        SheetProficiency::None => Proficiency::None,
        SheetProficiency::Half => Proficiency::Half,
        SheetProficiency::Proficient => Proficiency::Proficient,
        SheetProficiency::Expertise => Proficiency::Expertise,
    }
}

fn wire_proficiency(p: Proficiency) -> SheetProficiency {
    match p {
        Proficiency::None => SheetProficiency::None,
        Proficiency::Half => SheetProficiency::Half,
        Proficiency::Proficient => SheetProficiency::Proficient,
        Proficiency::Expertise => SheetProficiency::Expertise,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_maps_both_ways_with_its_ability() {
        for s in SHEET_SKILLS {
            let rules = skill(s);
            assert_eq!(
                serde_json::to_value(s).unwrap(),
                serde_json::to_value(rules).unwrap()
            );
        }
        assert_eq!(SHEET_SKILLS.len(), Skill::ALL.len());
        for a in SHEET_ABILITIES {
            assert_eq!(wire_ability(ability(a)), a);
        }
    }

    #[test]
    fn every_alignment_maps_both_ways() {
        let codes = |a| -> Vec<String> {
            let codes = alignment_codes(a);
            codes.iter().map(|&c| c.to_owned()).collect()
        };
        for a in ALIGNMENTS {
            assert_eq!(wire_alignment(&codes(a)), a);
        }
        assert_eq!(wire_alignment(&[]), SheetAlignment::None);
        assert_eq!(wire_alignment(&["E".to_owned()]), SheetAlignment::None);
    }
}
