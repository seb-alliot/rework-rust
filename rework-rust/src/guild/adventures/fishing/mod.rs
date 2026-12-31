//! Fishing, and the book of the fish caught (`fish` of `economyService.ts`, `rpgFishBook.ts`).
mod book;
mod casting;
mod prizes;

use runique::chrono::TimeDelta;
use runique::prelude::*;

pub use self::{
    book::{COMPLETE, FishBook, Tier},
    casting::{Cast, Catch, cast},
    prizes::Payout,
};

use base_database::db::now;
use entities_games::{
    rpg_fish::{Entity, Model as OwnFish},
    rpg_profile::Model as Player,
};
use guild_progression::players::Playing;

/// The wait between two catches.
const REST: TimeDelta = TimeDelta::minutes(5);

pub trait Angler {
    /// When the line may be cast again, `None` once it may.
    fn casts_again_at(&self) -> Option<NaiveDateTime>;
}

impl Angler for Player {
    fn casts_again_at(&self) -> Option<NaiveDateTime> {
        let again = self.last_fish? + REST;
        (again > now()).then_some(again)
    }
}

trait Waters: Playing {
    /// The species the server created or changed, the oldest first.
    fn own_fish(&self) -> impl Future<Output = Result<Vec<OwnFish>, DbErr>> + Send {
        async move {
            let data_id = self.data_id();
            search!(Entity => GuildId eq data_id, asc CreatedAt)
                .all(self.db())
                .await
        }
    }
}

impl<P: Playing> Waters for P {}
