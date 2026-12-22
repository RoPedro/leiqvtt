//! Dice rolls (`POST /api/v1/campaigns/{id}/rolls`, protocol `roll` module).
//!
//! The dice come from `model::dice` with the operating system's random source injected
//! (ARCHITECTURE.md §6). Rolls in a game are stored as chat entries.

use leiqvtt_model::dice::{Dice, DiceRng, Expr};
use leiqvtt_protocol::{
    ChatBody, ROLL_COUNT_MAX, ROLL_MODIFIER_MAX, ROLL_SIDES_MAX, RollLabel, RollRequest,
    RollResult, User,
};
use rand::RngExt;
use sqlx::SqlitePool;

use crate::campaigns::{self, CampaignError};

/// Why a roll was refused. Each maps to a stable API error code.
#[derive(Debug, thiserror::Error)]
pub enum RollError {
    #[error("the number of dice must be between 1 and {ROLL_COUNT_MAX}")]
    CountInvalid,
    #[error("a die must have between 2 and {ROLL_SIDES_MAX} sides")]
    SidesInvalid,
    #[error("the modifier must be between -{ROLL_MODIFIER_MAX} and {ROLL_MODIFIER_MAX}")]
    ModifierInvalid,
    #[error(transparent)]
    Campaign(#[from] CampaignError),
    #[error(transparent)]
    Chat(#[from] crate::chat::ChatError),
}

impl RollError {
    pub fn code(&self) -> &'static str {
        match self {
            RollError::CountInvalid => "roll_count_invalid",
            RollError::SidesInvalid => "roll_sides_invalid",
            RollError::ModifierInvalid => "roll_modifier_invalid",
            RollError::Campaign(e) => e.code(),
            RollError::Chat(e) => e.code(),
        }
    }
}

/// The operating system's random source, through `rand`'s thread-local generator.
pub(crate) struct OsDice;

impl DiceRng for OsDice {
    fn roll_die(&mut self, sides: u32) -> u32 {
        rand::rng().random_range(1..=sides)
    }
}

/// Validates and rolls. `rng` is injected so tests can use fixed dice.
pub fn roll_with(
    campaign_id: Option<&str>,
    request: &RollRequest,
    rng: &mut dyn DiceRng,
) -> Result<RollResult, RollError> {
    if !(1..=ROLL_COUNT_MAX).contains(&request.count) {
        return Err(RollError::CountInvalid);
    }
    if !(2..=ROLL_SIDES_MAX).contains(&request.sides) {
        return Err(RollError::SidesInvalid);
    }
    let modifier = request.modifier.unwrap_or(0);
    if modifier.abs() > ROLL_MODIFIER_MAX {
        return Err(RollError::ModifierInvalid);
    }
    let expr = Expr::Dice(Dice {
        count: request.count,
        sides: request.sides,
        keep: None,
    });
    let roll = expr.roll(rng);
    let dice: Vec<u32> = roll
        .dice
        .iter()
        .flat_map(|term| term.results.iter().map(|d| d.value))
        .collect();
    Ok(RollResult {
        id: uuid::Uuid::now_v7().to_string(),
        campaign_id: campaign_id.map(str::to_owned),
        count: request.count,
        sides: request.sides,
        modifier,
        visibility: request.visibility.unwrap_or_default(),
        total: roll.total + i64::from(modifier) * i64::from(request.count),
        dice,
        label: None,
    })
}

/// Rolls in a game: the roll is also added to the game's chat, for whoever its
/// visibility allows.
pub async fn roll(
    pool: &SqlitePool,
    hub: &crate::live::Hub,
    campaign_id: &str,
    roller: &User,
    request: &RollRequest,
) -> Result<RollResult, RollError> {
    roll_labeled(pool, hub, campaign_id, roller, request, None).await
}

/// [`roll`], with a label saying what the roll was for (sheet rolls).
pub async fn roll_labeled(
    pool: &SqlitePool,
    hub: &crate::live::Hub,
    campaign_id: &str,
    roller: &User,
    request: &RollRequest,
    label: Option<RollLabel>,
) -> Result<RollResult, RollError> {
    campaigns::get(pool, campaign_id).await?;
    let mut result = roll_with(Some(campaign_id), request, &mut OsDice)?;
    result.label = label;
    crate::chat::post(
        pool,
        hub,
        campaign_id,
        roller,
        ChatBody::Roll {
            roll: result.clone(),
        },
        result.visibility,
    )
    .await?;
    tracing::debug!(
        "{:?} rolled {}d{} ({:+} each, {:?}) in game {campaign_id}: {:?} = {}",
        roller.username,
        result.count,
        result.sides,
        result.modifier,
        result.visibility,
        result.dice,
        result.total
    );
    Ok(result)
}

/// Rolls outside any game.
pub fn roll_free(request: &RollRequest) -> Result<RollResult, RollError> {
    roll_with(None, request, &mut OsDice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use leiqvtt_protocol::RollVisibility;

    /// Returns 1, 2, 3, … wrapping at the die's size.
    struct Counting(u32);

    impl DiceRng for Counting {
        fn roll_die(&mut self, sides: u32) -> u32 {
            self.0 += 1;
            (self.0 - 1) % sides + 1
        }
    }

    fn request(count: u32, sides: u32, modifier: i32) -> RollRequest {
        RollRequest {
            count,
            sides,
            modifier: Some(modifier),
            visibility: Some(RollVisibility::Gm),
        }
    }

    #[test]
    fn modifier_is_added_to_each_die() {
        let result = roll_with(None, &request(3, 6, 2), &mut Counting(0)).unwrap();
        assert_eq!(result.dice, [1, 2, 3]);
        assert_eq!(result.total, (1 + 2) + (2 + 2) + (3 + 2));
        assert_eq!(result.visibility, RollVisibility::Gm);
    }

    #[test]
    fn limits() {
        let mut rng = Counting(0);
        let code =
            |r: RollRequest, rng: &mut Counting| roll_with(None, &r, rng).unwrap_err().code();
        assert_eq!(code(request(0, 6, 0), &mut rng), "roll_count_invalid");
        assert_eq!(code(request(101, 6, 0), &mut rng), "roll_count_invalid");
        assert_eq!(code(request(1, 1, 0), &mut rng), "roll_sides_invalid");
        assert_eq!(code(request(1, 6, -101), &mut rng), "roll_modifier_invalid");
        assert!(roll_with(None, &request(100, 100, -100), &mut rng).is_ok());
    }

    #[test]
    fn os_dice_stay_in_range() {
        let result = roll_with(None, &request(100, 20, 0), &mut OsDice).unwrap();
        assert!(result.dice.iter().all(|d| (1..=20).contains(d)));
    }
}
