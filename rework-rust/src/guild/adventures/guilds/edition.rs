//! The name, the emblem and the description of a guild, which only its leader changes.
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::ActiveValue::Unchanged;

use super::{AmongGuilds, missing};
use entities_games::rpg_guild::{ActiveModel, Entity, Model as Guild};
use guild_economy::formulaires::PlayerGuild;
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// The guild the player leads; `alone` refuses who has none, `not_theirs` who doesn't lead
/// it.
pub async fn led(
    player: &impl Playing,
    alone: &'static str,
    not_theirs: &'static str,
) -> Result<Guild, Stopped> {
    let known = player.player().await?;
    let Some(guild_id) = known.rpg_guild_id else {
        return Err(Refusal::of(alone, &[]).into());
    };
    let guild = Entity::find_by_id(guild_id).one(player.db()).await?;
    let guild = guild.ok_or_else(missing)?;
    if guild.owner_id != player.user_id() {
        return Err(Refusal::of(not_theirs, &[]).into());
    }
    Ok(guild)
}

/// Changes the guild they lead. An emblem left empty stays the same.
pub async fn edit(
    player: &impl Playing,
    name: &str,
    emblem: &str,
    description: &str,
) -> Result<Guild, Stopped> {
    let guild = led(player, "rpg_err_guild_none", "rpg_err_guild_edit_owner").await?;
    let sent = json!({ "name": name, "emoji": emblem, "description": description });
    let name = PlayerGuild::name_in(&sent["name"])?;
    if name.to_lowercase() != guild.name.to_lowercase() {
        player.name_is_free(name).await?;
    }
    let mut row = ActiveModel {
        id: Unchanged(guild.id),
        name: Set(name.to_string()),
        ..Default::default()
    };
    PlayerGuild::read_others(&sent, &mut row)?;
    Ok(row.update(player.db()).await?)
}
