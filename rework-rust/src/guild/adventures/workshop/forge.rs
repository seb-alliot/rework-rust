//! The forge: a piece of gear made stronger, one level at a time. A failure only costs the
//! coins (`rpgProgressionService.ts`).
use runique::prelude::DbErr;
use runique::sea_orm::DatabaseTransaction;

use super::worn::{WornPiece, WornPieces};
use crate::shops::village_perks;
use entities_games::rpg_profile::Model as Player;
use guild_progression::{
    objectives::Objectives,
    players::{
        Playing,
        copies::{Copies, Progression},
        slots::Slot,
    },
    purses::purchases::Purchase,
    quests::Objective,
    refusals::{Refusal, Stopped},
};
use guild_rpg::chance::{
    SeededRng,
    js_numbers::{power, rounded, rounded_i32},
};

pub const HIGHEST_LEVEL: i32 = 10;
/// The first levels never fail.
const SAFE_LEVELS: i32 = 3;
const LEAST_CHANCE: f64 = 0.25;
/// A village never makes a level certain: the last ones would no longer be a risk.
const MOST_CHANCE: f64 = 0.95;

/// What the next level of a piece costs, and how likely it is.
pub struct Quote {
    pub piece: WornPiece,
    pub price: i32,
    /// From 0 to 1.
    pub chance: f64,
}

impl Quote {
    /// `village` is what the village of the player adds to the chance.
    fn of(piece: WornPiece, village: f64) -> Self {
        let level = piece.progression.upgrade;
        let base = rounded(f64::from(piece.item.price) * 0.3).max(50.0);
        let chance = if level < SAFE_LEVELS {
            1.0
        } else {
            let own = (1.0 - f64::from(level - 2) * 0.09).max(LEAST_CHANCE);
            (own + village).min(MOST_CHANCE)
        };
        Self {
            piece,
            price: rounded_i32(base * power(1.55, level)),
            chance,
        }
    }

    pub const fn level(&self) -> i32 {
        self.piece.progression.upgrade
    }

    pub const fn is_at_the_top(&self) -> bool {
        self.level() >= HIGHEST_LEVEL
    }
}

/// A quote for each piece the player wears.
pub async fn quotes(player: &impl Playing, known: &Player) -> Result<Vec<Quote>, DbErr> {
    let pieces = known.pieces(player.db()).await?;
    let village = village_perks(player, known).await?.forge_success;
    let pieces = pieces.into_iter();
    Ok(pieces.map(|piece| Quote::of(piece, village)).collect())
}

impl Purchase for Quote {
    /// Whether the piece took the level.
    type Delivered = bool;

    fn price(&self, _: &Player) -> i32 {
        self.price
    }

    fn too_poor(&self, balance: i32, price: i32) -> Refusal {
        let values = [("cost", i64::from(price)), ("balance", i64::from(balance))];
        Refusal::counting("rpg_err_upgrade_cost", &values)
    }

    /// The price is that of the level read before: pressed twice, the second try would pay
    /// for a level the piece has already.
    async fn check(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let worn = self.piece.as_it_is(transaction, player).await?;
        if worn.is_none_or(|worn| worn.upgrade != self.level()) {
            return Err(Refusal::of("rpg_err_upgrade_failed", &[]).into());
        }
        Ok(())
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<bool, Stopped> {
        if !SeededRng::unguessable().happens(self.chance) {
            return Ok(false);
        }
        let raised = |worn: Progression| {
            Some(Progression {
                upgrade: worn.upgrade + 1,
                ..worn
            })
        };
        let item_id = &self.piece.item.id;
        Ok(player.rework_worn(transaction, item_id, raised).await?)
    }
}

/// Tries the next level of what is worn in `slot`; gives what was tried, and whether it
/// worked.
pub async fn forge(player: &impl Playing, slot: Slot) -> Result<(Quote, bool), Stopped> {
    let known = player.player().await?;
    let piece = known.piece_in(player.db(), slot).await?;
    let village = village_perks(player, &known).await?.forge_success;
    let quote = Quote::of(piece, village);
    if quote.is_at_the_top() {
        let most = HIGHEST_LEVEL.to_string();
        let values = [
            ("item", quote.piece.item.name.as_str()),
            ("max", most.as_str()),
        ];
        return Err(Refusal::of("rpg_err_upgrade_max", &values).into());
    }
    let bought = quote.buy(player).await?;
    let spent = i64::from(bought.price);
    player.count(Objective::CoinsSpent, spent).await;
    if bought.delivered {
        player.count(Objective::UpgradesSucceeded, 1).await;
    }
    Ok((quote, bought.delivered))
}
