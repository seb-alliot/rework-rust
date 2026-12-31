//! The players of the game, for all that is done in their name: [`Playing`] says who plays
//! and where, [`Character`] names the row they own. The traits of the other files, of
//! `objectives` and of `purses` add to one or the other what the game does with them.
pub mod bag;
pub mod copies;
mod regeneration;
pub mod rewards;
pub mod slots;
pub mod titles;

use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use crate::game_rules;
use entities_games::{
    economy_config::Model as Settings,
    rpg_profile::{Entity, Model as Player},
};

/// Somebody who plays on a server.
pub trait Playing: Sync + Sized {
    fn engine(&self) -> &AEngine;
    /// The server they play from: its roles, its channels, its day.
    fn guild_id(&self) -> &str;
    fn user_id(&self) -> &str;
    fn settings(&self) -> &Settings;

    fn db(&self) -> &ADb {
        &self.engine().db
    }

    /// The server that keeps the data, another one inside a network.
    fn data_id(&self) -> &str {
        &self.settings().guild_id
    }

    /// The rule `name` as the server set it.
    fn rule(&self, name: &str) -> i32 {
        game_rules::in_place(self.settings(), name)
    }

    /// Their character, created when they have none, with the health and the energy it
    /// recovered since.
    fn player(&self) -> impl Future<Output = Result<Player, DbErr>> + Send {
        regeneration::recovered(self.db(), self.settings(), self.user_id())
    }
}

/// A member named by hand: who is celebrated, who a task rewards.
pub struct Member<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub settings: &'a Settings,
}

impl Playing for Member<'_> {
    fn engine(&self) -> &AEngine {
        self.engine
    }

    fn guild_id(&self) -> &str {
        self.guild_id
    }

    fn user_id(&self) -> &str {
        self.user_id
    }

    fn settings(&self) -> &Settings {
        self.settings
    }
}

/// The row of a player: read, or only its identifier.
pub trait Character: Sync {
    fn profile_id(&self) -> &str;

    /// Holds the character until the transaction ends, and reads it. Whatever touches a
    /// bag, a slot or a price holds it first.
    fn hold(
        &self,
        transaction: &DatabaseTransaction,
    ) -> impl Future<Output = Result<Player, DbErr>> + Send {
        async move {
            let id = self.profile_id();
            Entity::find_by_id(id)
                .lock_exclusive()
                .one(transaction)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("rpg_profiles {id}")))
        }
    }
}

impl Character for Player {
    fn profile_id(&self) -> &str {
        &self.id
    }
}

impl Character for str {
    fn profile_id(&self) -> &str {
        self
    }
}
