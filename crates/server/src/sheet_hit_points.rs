//! Hit points and death saves on a sheet (protocol `sheet_hit_points`). The rules are in
//! `leiqvtt_dnd5e::hit_points`; this gives them the hit die from the compendium.

use leiqvtt_dnd5e::hit_points::{self, HitPointsError};
use leiqvtt_dnd5e::{Creature, class_features};
use leiqvtt_protocol::{
    ActorKind, SheetDeathSaves, SheetHitPoints, SheetHitPointsChange, UpdateSheetRequest,
};
use sqlx::SqlitePool;

use crate::compendium::browse;
use crate::sheets::Stored;

/// The hit die of the sheet's class.
pub(crate) async fn hit_die(
    pool: &SqlitePool,
    creature: &Creature,
) -> Result<Option<i32>, sqlx::Error> {
    let Some(choice) = &creature.class else {
        return Ok(None);
    };
    let class = browse::read_entry(pool, "class", &choice.class).await?;
    Ok(class.and_then(|c| class_features::hit_die(&c.data)))
}

/// Applied after the request's other changes, since the level and Constitution may move
/// the maximum.
pub(crate) fn apply(
    creature: &mut Creature,
    hit_die: Option<i32>,
    request: &UpdateSheetRequest,
) -> Result<(), HitPointsError> {
    let maximum = hit_points::maximum(creature, hit_die);
    let state = &mut creature.hit_point_state;
    let before = state.current(maximum);
    match &request.hit_points {
        None => {}
        Some(SheetHitPointsChange::Adjust(change)) => state.adjust(*change, maximum)?,
        Some(SheetHitPointsChange::Enter(entry)) => {
            state.enter(&entry.text, entry.shown, maximum)?;
        }
        Some(SheetHitPointsChange::Reset) => state.reset(maximum)?,
    }
    creature
        .death_saves
        .after_hit_points(before, state.current(maximum));
    if let Some(entry) = &request.temporary_hit_points {
        state.enter_temporary(&entry.text, entry.shown)?;
    }
    Ok(())
}

/// Whether the viewer may know them. Not a player looking at an NPC: its exact hit points stay with the GM
/// (docs/TODO.md §6, "Who sees what").
fn visible(stored: &Stored) -> bool {
    stored.kind != ActorKind::Npc || stored.can_edit
}

pub(crate) fn death_saves_to_wire(stored: &Stored) -> Option<SheetDeathSaves> {
    let saves = stored.creature.death_saves;
    visible(stored).then_some(SheetDeathSaves {
        successes: saves.successes,
        failures: saves.failures,
    })
}

pub(crate) fn to_wire(stored: &Stored) -> Option<SheetHitPoints> {
    if !visible(stored) {
        return None;
    }
    let max = hit_points::maximum(&stored.creature, stored.hit_die);
    let state = &stored.creature.hit_point_state;
    Some(SheetHitPoints {
        current: state.current(max),
        max,
        temporary: state.temporary,
    })
}
