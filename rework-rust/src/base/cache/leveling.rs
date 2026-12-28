//! The settings of a server's levels.
use runique::{prelude::*, utils::aliases::ADb};

use entities_progression::level_config::{Column, Entity};

/// Whether a member keeps the roles of the levels below theirs; `false` for a
/// server that never opened its levels.
///
/// The bot keeps the whole line a minute in Redis, under
/// `guild:{id}:level_config` (`getOrCreateLevelConfig`), emptied after each
/// write. Here the database is read each time, for now.
pub async fn stacks_rewards(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let stacks: Option<bool> = search!(Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(Column::StackRewards)
        .into_tuple()
        .one(db)
        .await?;
    Ok(stacks == Some(true))
}
