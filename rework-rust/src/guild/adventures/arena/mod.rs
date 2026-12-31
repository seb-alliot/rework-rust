//! The arena: duels between two characters of a server, their rating and what they win
//! (`rpgArenaService.ts`, `rpgArenaPolicy.ts`).
//!
//! Who is challenged doesn't have to be there: their character fights with the numbers of the
//! moment. Both start with all their health, and neither loses any: a duel costs energy and a
//! wait, nothing to who didn't ask for it.
pub mod duel;
pub mod ratings;
pub mod standings;

use runique::chrono::TimeDelta;
use runique::prelude::*;

use self::ratings::START;
use base_database::db::now;
use entities_games::{
    rpg_arena_record::{ActiveModel, Column, Entity},
    rpg_profile::Model as Player,
};
use guild_progression::{players::Playing, refusals::Refusal};

/// The rules of the server.
pub const LEAST_LEVEL: &str = "arenaMinLevel";
pub const ENERGY_COST: &str = "arenaEnergyCost";
const COOLDOWN: &str = "arenaCooldownMin";

/// What keeps a player from a duel right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hindrance {
    Level,
    Energy,
    /// Seconds until the next duel.
    Waiting(i64),
}

/// A player at the door of the arena.
trait Contending: Playing {
    fn arena_opened(&self) -> Result<(), Refusal> {
        if self.settings().arena_enabled {
            Ok(())
        } else {
            Err(Refusal::of("rpg_err_arena_closed", &[]))
        }
    }

    /// How long is left before the next duel of who fought last at `last`.
    fn left_since(&self, last: Option<NaiveDateTime>) -> Option<TimeDelta> {
        let wait = TimeDelta::minutes(i64::from(self.rule(COOLDOWN)));
        let left = last? + wait - now();
        (left > TimeDelta::zero()).then_some(left)
    }

    fn hindrance(&self, character: &Player, last: Option<NaiveDateTime>) -> Option<Hindrance> {
        if character.level < self.rule(LEAST_LEVEL) {
            return Some(Hindrance::Level);
        }
        if character.energy < self.rule(ENERGY_COST) {
            return Some(Hindrance::Energy);
        }
        let left = self.left_since(last)?;
        let seconds = (left.num_milliseconds() + 999).div_euclid(1_000);
        Some(Hindrance::Waiting(seconds))
    }

    fn too_tired(&self) -> Refusal {
        let cost = i64::from(self.rule(ENERGY_COST));
        Refusal::counting("rpg_err_arena_energy", &[("cost", cost)])
    }

    /// Puts players on the ladder, those already there left as they are.
    fn enlist(&self, user_ids: &[&str]) -> impl Future<Output = Result<(), DbErr>> + Send {
        async move {
            let rows = user_ids.iter().map(|user_id| ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(self.data_id().to_string()),
                user_id: Set((*user_id).to_string()),
                rating: Set(START),
                best_rating: Set(START),
                created_at: Set(now()),
                updated_at: Set(now()),
                ..Default::default()
            });
            Entity::insert_many(rows)
                .on_conflict_do_nothing_on([Column::GuildId, Column::UserId])
                .exec_without_returning(self.db())
                .await?;
            Ok(())
        }
    }
}

impl<P: Playing> Contending for P {}
