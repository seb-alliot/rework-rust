//! What the actions of a player move: the quests of the server, then their campaign.
pub mod campaign;

use runique::prelude::*;

use self::campaign::Advance;
use crate::{
    players::Playing,
    quests::{self, Action, Objective},
};

pub trait Objectives: Playing {
    /// Counts an action of the game: what it adds, or where the player stands for a level.
    /// Called once the action is written; a failure is only logged, and never undoes it.
    /// Gives what it reached in the campaign.
    fn count(&self, objective: Objective, amount: i64) -> impl Future<Output = Advance> + Send {
        async move {
            let (engine, guild_id, user_id) = (self.engine(), self.guild_id(), self.user_id());
            let action = Action::default();
            quests::track(engine, guild_id, user_id, objective.clone(), amount, action).await;
            let reached = campaign::follow(self, &objective, amount).await;
            reached.unwrap_or_else(|error| {
                tracing::error!(%error, guild_id, user_id, "campagne non avancée");
                Advance::default()
            })
        }
    }
}

impl<P: Playing> Objectives for P {}
