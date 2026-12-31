//! Joining a guild and leaving it.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{AmongGuilds, Fellow, capacity, held, missing};
use entities_games::{
    rpg_guild::{ActiveModel, Model as Guild},
    rpg_profile::{Column as Player, Entity as Players, Model as Character},
};
use guild_progression::{
    players::{Character as _, Playing},
    refusals::{Refusal, Stopped},
};

fn may_join(character: &Character) -> Result<(), Refusal> {
    if character.rpg_guild_id.is_some() {
        Err(Refusal::of("rpg_err_guild_leave_first", &[]))
    } else {
        Ok(())
    }
}

/// Joins a guild of the server while it has room.
pub async fn join(player: &impl Playing, guild_id: &str) -> Result<Guild, Stopped> {
    player.guilds_opened()?;
    let known = player.player().await?;
    may_join(&known)?;
    let transaction = player.db().begin().await?;
    let character = known.hold(&transaction).await?;
    may_join(&character)?;
    let guild = held(&transaction, guild_id).await?;
    if guild.guild_id != player.data_id() {
        return Err(missing().into());
    }
    // Bot: the members were counted before the guild was held, and two could take its last
    // place.
    let members = search!(Players => RpgGuildId eq guild_id)
        .into_select()
        .count(&transaction)
        .await?;
    if i64::try_from(members).unwrap_or(i64::MAX) >= i64::from(capacity(guild.level)) {
        return Err(Refusal::of("rpg_err_guild_full", &[]).into());
    }
    let joined = Some(guild.id.clone());
    character.move_to(&transaction, joined).await?;
    transaction.commit().await?;
    Ok(guild)
}

/// The same, by the name they typed.
pub async fn join_named(player: &impl Playing, name: &str) -> Result<Guild, Stopped> {
    match player.guild_named(name.trim()).await? {
        Some(guild) => join(player, &guild.id).await,
        None => Err(Refusal::of("rpg_guild_not_found_desc", &[]).into()),
    }
}

/// Leaves their guild. A leader leaves it to another member, or dissolves it when they were
/// alone.
pub async fn leave(player: &impl Playing) -> Result<(), Stopped> {
    let known = player.player().await?;
    let transaction = player.db().begin().await?;
    let character = known.hold(&transaction).await?;
    let guild = character
        .held_guild(&transaction, "rpg_err_guild_not_member")
        .await?;
    character.move_to(&transaction, None).await?;
    if guild.owner_id == character.user_id {
        // Bot: the guild wasn't held. Who joined meanwhile saw it dissolved, and it could be
        // left to somebody who was leaving too.
        succeed(&transaction, guild).await?;
    }
    transaction.commit().await?;
    Ok(())
}

async fn succeed(transaction: &DatabaseTransaction, guild: Guild) -> Result<(), DbErr> {
    let next = search!(Players => RpgGuildId eq guild.id.as_str())
        .into_select()
        .select_only()
        .column(Player::UserId)
        .into_tuple::<String>()
        .one(transaction)
        .await?;
    match next {
        Some(leader) => {
            let mut row = ActiveModel::from(guild);
            row.owner_id = Set(leader);
            row.update(transaction).await?;
        }
        None => {
            guild.delete(transaction).await?;
        }
    }
    Ok(())
}
