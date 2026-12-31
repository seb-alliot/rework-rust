//! `/games`, `/dice`, `/rps`, `/roulette` and `/guess`.
pub mod dice;
pub mod games;
pub mod guess;
pub mod proposals;
pub mod roulette;
pub mod rps;

use runique::prelude::*;

use crate::purses::{
    answers::Said,
    typed::{STAKE, Typed},
};
use base_discord::requests::messages::Message;
use discord_game_screens::Seat;
use discord_shared::sending::calls::CommandCall;
use guild_progression::{
    players::Playing,
    purses::bets::{Played, StakedGame},
    refusals::{Refusal, Stopped},
};

/// A game played for the stake typed after its command: each tells its own result.
pub trait Wager: StakedGame {
    /// Told where the economy is closed.
    const CLOSED: &'static str = "b3_economy_disabled_desc";

    fn told(
        &self,
        seat: &Seat<'_>,
        stake: i32,
        played: Played<Self::Outcome>,
    ) -> impl Future<Output = Result<Message, DbErr>> + Send;

    fn wager(
        &self,
        call: &CommandCall,
        seat: &Seat<'_>,
    ) -> impl Future<Output = Result<Said, Stopped>> + Send {
        async move {
            if !seat.settings().enabled {
                return Err(Refusal::of(Self::CLOSED, &[]).into());
            }
            let stake = call.whole(STAKE).unwrap_or(0);
            let played = self.bet(seat, stake).await?;
            Ok(Said::ToAll(self.told(seat, stake, played).await?))
        }
    }
}
