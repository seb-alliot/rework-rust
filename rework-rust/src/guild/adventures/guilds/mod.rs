//! The guilds the players found: who is in them, what they pay for together, and how they
//! stand against each other (`economyService.ts`, `rpgGuildDirectoryService.ts`,
//! `rpgGuildBuildingService.ts`, `rpgClanWarService.ts`).
//!
//! Whoever changes a guild holds their character first, then the guild, always in this
//! order.
pub mod directory;
pub mod edition;
pub mod founding;
pub mod membership;
pub mod treasury;
pub mod village;
pub mod war;

use runique::prelude::*;
use runique::sea_orm::{ActiveValue::Unchanged, DatabaseTransaction};

use entities_games::{
    rpg_guild::{Entity, Model as Guild},
    rpg_profile::{ActiveModel, Column as Player, Entity as Players, Model as Character},
};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

pub use guild_economy::people::guilds::capacity;

fn missing() -> Refusal {
    Refusal::of("rpg_err_guild_missing", &[])
}

/// The guild, held until the transaction ends.
async fn held(transaction: &DatabaseTransaction, guild_id: &str) -> Result<Guild, Stopped> {
    let guild = Entity::find_by_id(guild_id)
        .lock_exclusive()
        .one(transaction)
        .await?;
    Ok(guild.ok_or_else(missing)?)
}

/// The members of a guild and their levels, the strongest first.
pub async fn roster(db: &ADb, guild_id: &str) -> Result<Vec<(String, i32)>, DbErr> {
    search!(Players => RpgGuildId eq guild_id, desc Level)
        .into_select()
        .select_only()
        .columns([Player::UserId, Player::Level])
        .into_tuple()
        .all(db)
        .await
}

/// How many members each guild of a server has; none for an empty one.
async fn member_counts(db: &ADb, data_id: &str) -> Result<HashMap<String, i64>, DbErr> {
    let counts: Vec<(String, i64)> = search!(Players => GuildId eq data_id, RpgGuildId not_null)
        .into_select()
        .select_only()
        .column(Player::RpgGuildId)
        .column_as(Player::Id.count(), "members")
        .group_by(Player::RpgGuildId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}

trait AmongGuilds: Playing {
    fn guilds_opened(&self) -> Result<(), Refusal> {
        if self.settings().guilds_enabled {
            Ok(())
        } else {
            Err(Refusal::of("rpg_err_guilds_disabled", &[]))
        }
    }

    /// The guild of the server with this name, whatever its capitals.
    fn guild_named(&self, name: &str) -> impl Future<Output = Result<Option<Guild>, DbErr>> + Send {
        search!(Entity => GuildId eq self.data_id(), Name iexact name).first(self.db())
    }

    /// Refuses a name another guild already has.
    fn name_is_free(&self, name: &str) -> impl Future<Output = Result<(), Stopped>> + Send {
        async move {
            match self.guild_named(name).await? {
                Some(twin) => {
                    let values = [("name", twin.name.as_str())];
                    Err(Refusal::of("rpg_err_guild_name_taken", &values).into())
                }
                None => Ok(()),
            }
        }
    }
}

impl<P: Playing> AmongGuilds for P {}

/// The character of a member, held already.
trait Fellow {
    /// Their guild, held too; `alone` is the refusal of who has none.
    fn held_guild(
        &self,
        transaction: &DatabaseTransaction,
        alone: &'static str,
    ) -> impl Future<Output = Result<Guild, Stopped>> + Send;

    fn move_to(
        &self,
        transaction: &DatabaseTransaction,
        guild_id: Option<String>,
    ) -> impl Future<Output = Result<(), DbErr>> + Send;
}

impl Fellow for Character {
    async fn held_guild(
        &self,
        transaction: &DatabaseTransaction,
        alone: &'static str,
    ) -> Result<Guild, Stopped> {
        match self.rpg_guild_id.as_deref() {
            Some(guild_id) => held(transaction, guild_id).await,
            None => Err(Refusal::of(alone, &[]).into()),
        }
    }

    async fn move_to(
        &self,
        transaction: &DatabaseTransaction,
        guild_id: Option<String>,
    ) -> Result<(), DbErr> {
        let row = ActiveModel {
            id: Unchanged(self.id.clone()),
            rpg_guild_id: Set(guild_id),
            ..Default::default()
        };
        row.update(transaction).await?;
        Ok(())
    }
}
