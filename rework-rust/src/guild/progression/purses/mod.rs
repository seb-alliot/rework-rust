//! The coins a player gains, gives and spends by themselves (`economyService.ts`).
//!
//! [`Purse`] is what the commands and the screens share. A game of chance is a
//! [`bets::StakedGame`], and whatever is bought a [`purchases::Purchase`].
pub mod bets;
mod daily;
pub mod purchases;
mod transfers;
mod work;

use runique::prelude::*;

pub use self::{daily::Daily, transfers::Balances, work::Work};
use crate::{
    daily_gains::{self, Gained},
    players::Playing,
    refusals::{Refusal, Stopped},
};

pub trait Purse: Playing {
    /// Claims the coins of the day, more for each day in a row.
    fn daily(&self) -> impl Future<Output = Result<Daily, Stopped>> + Send {
        async move {
            self.opened()?;
            daily::claim(self).await
        }
    }

    /// Works for a salary and some experience.
    fn work(&self) -> impl Future<Output = Result<Work, Stopped>> + Send {
        async move {
            self.opened()?;
            work::work(self).await
        }
    }

    /// Gives coins to another member. Neither gains nor loses count for their recap.
    fn transfer(
        &self,
        receiver_id: &str,
        amount: i32,
    ) -> impl Future<Output = Result<Balances, Stopped>> + Send {
        transfers::transfer(self, receiver_id, amount)
    }

    /// Refuses when the server closed its economy.
    fn opened(&self) -> Result<(), Refusal> {
        if self.settings().enabled {
            Ok(())
        } else {
            Err(Refusal::of("eco_err_module_disabled", &[]))
        }
    }

    /// Counts coins gained in the recap of the player, once they are written.
    fn count_coins(&self, coins: i64) -> impl Future<Output = ()> + Send {
        async move {
            let gained = Gained {
                coins,
                ..Gained::default()
            };
            daily_gains::count(self.db(), self.guild_id(), self.user_id(), gained).await;
        }
    }
}

impl<P: Playing> Purse for P {}
