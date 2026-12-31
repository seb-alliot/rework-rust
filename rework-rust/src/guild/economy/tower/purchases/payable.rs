//! Whether what a reward gives is still there to give, asked before the player pays.
use runique::prelude::*;

use base_discord::{DiscordError, rights::reach::BotReach, server_content::server};
use base_writing::sent_values::Filled;
use entities_games::{rpg_title as title, rpg_tower_reward::Model as Reward};
use guild_progression::{
    levels::reward_roles::is_given_by_itself,
    players::{Playing, rewards::Rewarded, slots::MOST_BONUS_ENERGY},
    quests::teams,
};

/// `false` for an item, a title or a role that is gone, for energy the character has no
/// room for, and for points that would reach no team when they are all there is.
pub(super) async fn can_be_paid(player: &impl Playing, reward: &Reward) -> Result<bool, DbErr> {
    let (db, guild_id, data_id) = (player.db(), player.guild_id(), player.data_id());
    let item_name = reward.item_name.filled();
    if let Some(name) = item_name
        && player.item_named(name).await?.is_none()
    {
        return Ok(false);
    }
    if let Some(title_id) = reward.title_id.as_deref() {
        let known = search!(title::Entity => Id eq title_id, GuildId eq data_id);
        if known.count(db).await? == 0 {
            return Ok(false);
        }
    }
    if let Some(role_id) = reward.role_id.as_deref() {
        let is_given = is_role_given(guild_id, role_id).await
            || (data_id != guild_id && is_role_given(data_id, role_id).await);
        if !is_given {
            return Ok(false);
        }
    }
    if reward.max_energy > 0 && player.player().await?.bonus_max_energy >= MOST_BONUS_ENERGY {
        return Ok(false);
    }
    // Bot: the points weren't looked at, and were paid for nothing.
    if is_only_points(reward) {
        return teams::may_receive(db, guild_id, player.user_id()).await;
    }
    Ok(true)
}

fn is_only_points(reward: &Reward) -> bool {
    let has_numbers = reward.coins > 0
        || reward.xp > 0
        || reward.max_energy > 0
        || reward.reclass_vouchers > 0
        || (reward.stat.is_some() && reward.stat_amount > 0);
    let has_names =
        reward.item_name.is_some() || reward.title_id.is_some() || reward.role_id.is_some();
    reward.clan_points > 0 && !has_numbers && !has_names
}

/// A server that can't be read gives nothing: better not to sell.
async fn is_role_given(guild_id: &str, role_id: &str) -> bool {
    let asked = async {
        let known = server::server(guild_id).await?;
        let known = known.as_ref().as_ref();
        if !known.is_some_and(|server| is_given_by_itself(server, role_id)) {
            return Ok(false);
        }
        Ok::<bool, DiscordError>(BotReach::on(guild_id).await?.may_give(role_id))
    };
    asked.await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, role_id, "rôle d'une récompense de la Tour illisible");
        false
    })
}
