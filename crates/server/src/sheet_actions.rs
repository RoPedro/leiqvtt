//! Attacks and spells on a sheet (protocol `sheet_action` module, docs/TODO.md §6).
//!
//! Stored inside the sheet's definition (`actors.definition`, the rules crate's
//! `Creature::actions`) and edited through [`sheets::modify`], so the same retry and
//! live update rules apply. Every number is computed by `leiqvtt_dnd5e::actions`.

use leiqvtt_dnd5e::actions::{
    self, ACTIONS_MAX, AbilityChoice, Action, ActionKind, ActionSave, AttackRoll, Cast,
    CompendiumRef, DamagePart, LevelDice, SaveDc,
};
use leiqvtt_dnd5e::{Creature, DamageType, drafts};
use leiqvtt_model::dice::Roll;
use leiqvtt_protocol::{
    ChatBody, Sheet, SheetAction, SheetActionAbility, SheetActionCard, SheetActionDefinition,
    SheetActionDraftRequest, SheetActionKind, SheetActionRollRequest, SheetActionSave,
    SheetActionSource, SheetAttack, SheetAttackRoll, SheetDamage, SheetDamageRoll, SheetDamageType,
    SheetDiceResult, SheetLevelDice, SheetSaveCall, SheetSaveDc, User, UserRole,
};
use sqlx::SqlitePool;

use crate::compendium::browse::{self, Viewer};
use crate::live::Hub;
use crate::rolls::OsDice;
use crate::sheets::{self, SheetError, ability, wire_ability};

/// Adds an action at the end of the list.
pub async fn create(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    definition: &SheetActionDefinition,
) -> Result<Sheet, SheetError> {
    let id = uuid::Uuid::now_v7().to_string();
    let action = from_wire(&id, definition);
    actions::validate(&action)?;
    sheets::modify(pool, hub, campaign_id, document_id, editor, |creature| {
        if creature.actions.len() >= ACTIONS_MAX {
            return Err(SheetError::TooManyActions);
        }
        creature.actions.push(action.clone());
        Ok(())
    })
    .await
}

/// Replaces an action's definition, keeping its place in the list.
pub async fn update(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    action_id: &str,
    definition: &SheetActionDefinition,
) -> Result<Sheet, SheetError> {
    let action = from_wire(action_id, definition);
    actions::validate(&action)?;
    sheets::modify(pool, hub, campaign_id, document_id, editor, |creature| {
        let slot = creature
            .actions
            .iter_mut()
            .find(|a| a.id == action_id)
            .ok_or(SheetError::ActionNotFound)?;
        *slot = action.clone();
        Ok(())
    })
    .await
}

pub async fn delete(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    editor: &User,
    action_id: &str,
) -> Result<Sheet, SheetError> {
    sheets::modify(pool, hub, campaign_id, document_id, editor, |creature| {
        let before = creature.actions.len();
        creature.actions.retain(|a| a.id != action_id);
        if creature.actions.len() == before {
            return Err(SheetError::ActionNotFound);
        }
        Ok(())
    })
    .await
}

/// Rolls an action and posts the card to the chat. With an attack, the d20 comes first;
/// the damage follows at once if the sheet rolls damage automatically (or there is no
/// attack), otherwise the card offers a button that rolls it later (`damage_for`).
pub async fn roll(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    document_id: &str,
    roller: &User,
    action_id: &str,
    request: &SheetActionRollRequest,
) -> Result<SheetActionCard, SheetError> {
    let stored = sheets::load(pool, campaign_id, document_id, roller).await?;
    if !stored.can_edit {
        return Err(SheetError::Forbidden);
    }
    let creature = &stored.creature;
    let action = creature
        .actions
        .iter()
        .find(|a| a.id == action_id)
        .ok_or(SheetError::ActionNotFound)?;
    let mut rng = OsDice;

    let mut card = SheetActionCard {
        document_id: stored.document_id.clone(),
        sheet_name: stored.name.clone(),
        action_id: action.id.clone(),
        action_name: action.name.clone(),
        action_kind: wire_kind(action.kind),
        slot_level: None,
        attack: None,
        damage: Vec::new(),
        save: None,
        damage_pending: false,
        critical: false,
    };
    let mut visibility = request.visibility.unwrap_or_default();

    let cast = if let Some(entry_id) = &request.damage_for {
        // The damage of an earlier attack: its crit and slot, its visibility.
        let (body, entry_visibility) = crate::chat::find(pool, campaign_id, entry_id, roller)
            .await?
            .ok_or(SheetError::RollNotFound)?;
        let ChatBody::SheetAction { card: earlier } = body else {
            return Err(SheetError::RollNotFound);
        };
        if earlier.document_id != stored.document_id || earlier.action_id != action.id {
            return Err(SheetError::RollNotFound);
        }
        let Some(attack) = earlier.attack else {
            return Err(SheetError::RollNotFound);
        };
        visibility = request.visibility.unwrap_or(entry_visibility);
        Cast {
            slot_level: earlier.slot_level,
            critical: attack.critical,
        }
    } else {
        let slot_level = actions::slot_level(action, request.slot_level)?;
        let mut critical = false;
        if let Some(attack) = &action.attack {
            let outcome = actions::roll_attack(creature, attack, &mut rng);
            critical = outcome.critical;
            card.attack = Some(SheetAttackRoll {
                natural: outcome.natural,
                bonus: outcome.bonus,
                total: outcome.total,
                critical: outcome.critical,
                fumble: outcome.fumble,
            });
        }
        card.save = action.save.as_ref().map(|save| SheetSaveCall {
            ability: wire_ability(save.ability),
            dc: actions::save_dc(creature, save),
            half_on_success: save.half_on_success,
            effect: save.effect.clone(),
        });
        Cast {
            slot_level,
            critical,
        }
    };
    card.slot_level = cast.slot_level;

    let roll_now = request.damage_for.is_some() || action.attack.is_none() || creature.auto_damage;
    if roll_now {
        card.critical = cast.critical;
        card.damage = actions::roll_damage(creature, action, cast, &mut rng)?
            .into_iter()
            .map(|outcome| SheetDamageRoll {
                formula: outcome.formula,
                damage_type: outcome.damage_type.map(wire_damage_type),
                dice: dice_results(&outcome.roll),
                total: outcome.roll.total,
            })
            .collect();
    } else {
        card.damage_pending = !action.damage.is_empty();
    }

    crate::chat::post(
        pool,
        hub,
        campaign_id,
        roller,
        ChatBody::SheetAction { card: card.clone() },
        visibility,
    )
    .await?;
    tracing::debug!(
        "{:?} rolled an action from sheet {document_id} in game {campaign_id}",
        roller.username
    );
    Ok(card)
}

/// A compendium weapon or spell as an action definition, not stored. Read with the
/// asker's view of the compendium, so hidden entries stay hidden.
pub async fn draft(
    pool: &SqlitePool,
    campaign_id: &str,
    asker: &User,
    request: &SheetActionDraftRequest,
) -> Result<SheetActionDefinition, SheetError> {
    if !matches!(request.kind.as_str(), "item" | "spell") {
        return Err(SheetError::NotActionable);
    }
    let campaign = crate::campaigns::get(pool, campaign_id)
        .await
        .map_err(|_| SheetError::EntryNotFound)?;
    let viewer = Viewer {
        is_gm: asker.role == UserRole::Admin,
        all_editions: request.all_editions.unwrap_or(false),
    };
    let entry = browse::read(pool, &campaign, viewer, &request.kind, &request.key)
        .await?
        .ok_or(SheetError::EntryNotFound)?;
    let action = if entry.kind == "spell" {
        drafts::spell(&entry.key, &entry.data)
    } else {
        drafts::weapon(&entry.key, &entry.data).map_err(|_| SheetError::NotActionable)?
    };
    Ok(to_definition(&action))
}

fn dice_results(roll: &Roll) -> Vec<SheetDiceResult> {
    roll.dice
        .iter()
        .map(|term| SheetDiceResult {
            sides: term.dice.sides,
            values: term.results.iter().map(|d| d.value).collect(),
        })
        .collect()
}

/// An action with its numbers, as the sheet shows it.
pub(crate) fn wire_action(creature: &Creature, action: &Action) -> SheetAction {
    let line = actions::action_line(creature, action);
    SheetAction {
        id: action.id.clone(),
        definition: to_definition(action),
        attack_bonus: line.attack_bonus,
        save_dc: line.save_dc,
        damage_formulas: line.damage,
    }
}

// Wire ⇄ rules. The protocol crate doesn't depend on the rules crate, so these spell
// out each field.

fn from_wire(id: &str, d: &SheetActionDefinition) -> Action {
    Action {
        id: id.to_owned(),
        kind: match d.kind {
            SheetActionKind::Attack => ActionKind::Attack,
            SheetActionKind::Spell => ActionKind::Spell,
        },
        name: d.name.trim().to_owned(),
        attack: d.attack.as_ref().map(|a| AttackRoll {
            ability: choice(a.ability),
            proficient: a.proficient,
            bonus: a.bonus,
            crit_threshold: a.crit_threshold,
        }),
        damage: d
            .damage
            .iter()
            .map(|p| DamagePart {
                dice: p.dice.trim().to_owned(),
                ability: choice(p.ability),
                bonus: p.bonus,
                damage_type: p.damage_type.map(damage_type),
                crit_dice: p.crit_dice.trim().to_owned(),
                level_dice: p
                    .level_dice
                    .iter()
                    .map(|l| LevelDice {
                        level: l.level,
                        dice: l.dice.trim().to_owned(),
                    })
                    .collect(),
                upcast_dice: p.upcast_dice.trim().to_owned(),
            })
            .collect(),
        save: d.save.as_ref().map(|s| ActionSave {
            ability: ability(s.ability),
            dc: match s.dc {
                SheetSaveDc::Spellcasting => SaveDc::Spellcasting,
                SheetSaveDc::Fixed(dc) => SaveDc::Fixed(dc),
            },
            half_on_success: s.half_on_success,
            effect: s.effect.trim().to_owned(),
        }),
        range: d.range.trim().to_owned(),
        description: d.description.trim_end().to_owned(),
        spell_level: match d.kind {
            SheetActionKind::Spell => d.spell_level,
            SheetActionKind::Attack => None,
        },
        compendium: d.source.as_ref().map(|s| CompendiumRef {
            kind: s.kind.clone(),
            key: s.key.clone(),
        }),
    }
}

fn to_definition(a: &Action) -> SheetActionDefinition {
    SheetActionDefinition {
        kind: wire_kind(a.kind),
        name: a.name.clone(),
        attack: a.attack.as_ref().map(|at| SheetAttack {
            ability: wire_choice(at.ability),
            proficient: at.proficient,
            bonus: at.bonus,
            crit_threshold: at.crit_threshold,
        }),
        damage: a
            .damage
            .iter()
            .map(|p| SheetDamage {
                dice: p.dice.clone(),
                ability: wire_choice(p.ability),
                bonus: p.bonus,
                damage_type: p.damage_type.map(wire_damage_type),
                crit_dice: p.crit_dice.clone(),
                level_dice: p
                    .level_dice
                    .iter()
                    .map(|l| SheetLevelDice {
                        level: l.level,
                        dice: l.dice.clone(),
                    })
                    .collect(),
                upcast_dice: p.upcast_dice.clone(),
            })
            .collect(),
        save: a.save.as_ref().map(|s| SheetActionSave {
            ability: wire_ability(s.ability),
            dc: match s.dc {
                SaveDc::Spellcasting => SheetSaveDc::Spellcasting,
                SaveDc::Fixed(dc) => SheetSaveDc::Fixed(dc),
            },
            half_on_success: s.half_on_success,
            effect: s.effect.clone(),
        }),
        range: a.range.clone(),
        description: a.description.clone(),
        spell_level: a.spell_level,
        source: a.compendium.as_ref().map(|c| SheetActionSource {
            kind: c.kind.clone(),
            key: c.key.clone(),
        }),
    }
}

fn wire_kind(kind: ActionKind) -> SheetActionKind {
    match kind {
        ActionKind::Attack => SheetActionKind::Attack,
        ActionKind::Spell => SheetActionKind::Spell,
    }
}

fn choice(c: SheetActionAbility) -> AbilityChoice {
    match c {
        SheetActionAbility::None => AbilityChoice::None,
        SheetActionAbility::Str => AbilityChoice::Str,
        SheetActionAbility::Dex => AbilityChoice::Dex,
        SheetActionAbility::Con => AbilityChoice::Con,
        SheetActionAbility::Int => AbilityChoice::Int,
        SheetActionAbility::Wis => AbilityChoice::Wis,
        SheetActionAbility::Cha => AbilityChoice::Cha,
        SheetActionAbility::Finesse => AbilityChoice::Finesse,
        SheetActionAbility::Spellcasting => AbilityChoice::Spellcasting,
    }
}

fn wire_choice(c: AbilityChoice) -> SheetActionAbility {
    match c {
        AbilityChoice::None => SheetActionAbility::None,
        AbilityChoice::Str => SheetActionAbility::Str,
        AbilityChoice::Dex => SheetActionAbility::Dex,
        AbilityChoice::Con => SheetActionAbility::Con,
        AbilityChoice::Int => SheetActionAbility::Int,
        AbilityChoice::Wis => SheetActionAbility::Wis,
        AbilityChoice::Cha => SheetActionAbility::Cha,
        AbilityChoice::Finesse => SheetActionAbility::Finesse,
        AbilityChoice::Spellcasting => SheetActionAbility::Spellcasting,
    }
}

fn damage_type(t: SheetDamageType) -> DamageType {
    match t {
        SheetDamageType::Acid => DamageType::Acid,
        SheetDamageType::Bludgeoning => DamageType::Bludgeoning,
        SheetDamageType::Cold => DamageType::Cold,
        SheetDamageType::Fire => DamageType::Fire,
        SheetDamageType::Force => DamageType::Force,
        SheetDamageType::Lightning => DamageType::Lightning,
        SheetDamageType::Necrotic => DamageType::Necrotic,
        SheetDamageType::Piercing => DamageType::Piercing,
        SheetDamageType::Poison => DamageType::Poison,
        SheetDamageType::Psychic => DamageType::Psychic,
        SheetDamageType::Radiant => DamageType::Radiant,
        SheetDamageType::Slashing => DamageType::Slashing,
        SheetDamageType::Thunder => DamageType::Thunder,
    }
}

fn wire_damage_type(t: DamageType) -> SheetDamageType {
    match t {
        DamageType::Acid => SheetDamageType::Acid,
        DamageType::Bludgeoning => SheetDamageType::Bludgeoning,
        DamageType::Cold => SheetDamageType::Cold,
        DamageType::Fire => SheetDamageType::Fire,
        DamageType::Force => SheetDamageType::Force,
        DamageType::Lightning => SheetDamageType::Lightning,
        DamageType::Necrotic => SheetDamageType::Necrotic,
        DamageType::Piercing => SheetDamageType::Piercing,
        DamageType::Poison => SheetDamageType::Poison,
        DamageType::Psychic => SheetDamageType::Psychic,
        DamageType::Radiant => SheetDamageType::Radiant,
        DamageType::Slashing => SheetDamageType::Slashing,
        DamageType::Thunder => SheetDamageType::Thunder,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_round_trip_through_the_rules_crate() {
        let all_choices = [
            SheetActionAbility::None,
            SheetActionAbility::Str,
            SheetActionAbility::Dex,
            SheetActionAbility::Con,
            SheetActionAbility::Int,
            SheetActionAbility::Wis,
            SheetActionAbility::Cha,
            SheetActionAbility::Finesse,
            SheetActionAbility::Spellcasting,
        ];
        for c in all_choices {
            assert_eq!(wire_choice(choice(c)), c);
            assert_eq!(
                serde_json::to_value(c).unwrap(),
                serde_json::to_value(choice(c)).unwrap()
            );
        }
        for t in DamageType::ALL {
            assert_eq!(damage_type(wire_damage_type(t)), t);
            assert_eq!(
                serde_json::to_value(t).unwrap(),
                serde_json::to_value(wire_damage_type(t)).unwrap()
            );
        }
        let definition = SheetActionDefinition {
            kind: SheetActionKind::Spell,
            name: "Meteor Swarm".into(),
            damage: vec![
                SheetDamage {
                    dice: "20d6".into(),
                    damage_type: Some(SheetDamageType::Fire),
                    ..SheetDamage::default()
                },
                SheetDamage {
                    dice: "20d6".into(),
                    damage_type: Some(SheetDamageType::Bludgeoning),
                    ..SheetDamage::default()
                },
            ],
            save: Some(SheetActionSave {
                ability: leiqvtt_protocol::SheetAbility::Dex,
                dc: SheetSaveDc::Fixed(19),
                half_on_success: true,
                effect: String::new(),
            }),
            spell_level: Some(9),
            ..SheetActionDefinition::default()
        };
        assert_eq!(to_definition(&from_wire("x", &definition)), definition);
    }
}
