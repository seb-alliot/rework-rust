//! The arena: who to fight, the duel and the ranking.
mod report;
mod standings;

pub use self::standings::{ARENA, ArenaScreen};

use runique::prelude::*;

use discord_game_screens::{Route, Screen, Seat};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_adventures::arena::duel;
use guild_progression::{players::Playing, refusals::Stopped};

/// `false` for a button that isn't about the arena.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    match route.action {
        "nav" if route.part(0) == Some(ARENA) => ArenaScreen.show(seat).await?,
        standings::FIGHT => {
            let chosen = pressed.values.first().map(String::as_str);
            fight(seat, chosen.unwrap_or_default()).await?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

async fn fight(seat: &Seat<'_>, opponent_id: &str) -> Result<(), Failed> {
    match duel::fight(seat, opponent_id).await {
        Ok(fought) => seat.show(report::view(seat, opponent_id, &fought)).await,
        Err(Stopped::Database(error)) => {
            tracing::error!(%error, guild_id = seat.guild_id(), "duel d'arène impossible");
            seat.tell_error(seat.said("rpg_arena_failed")).await
        }
        Err(why) => seat.refuse(why).await,
    }
}

trait Streaks {
    /// The duels won or lost in a row.
    fn streak(&self, streak: i32) -> String;
}

impl Streaks for Seat<'_> {
    fn streak(&self, streak: i32) -> String {
        let text = match streak {
            0 => return self.said("rpg_arena_streak_none"),
            1.. => "rpg_arena_streak_wins",
            _ => "rpg_arena_streak_losses",
        };
        let count = streak.unsigned_abs().to_string();
        self.said_with(text, &[("count", &count)])
    }
}
