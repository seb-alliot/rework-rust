//! The channels without a mode of their own write as their category says. Discord copies
//! its rules at their birth only: when it changes, they are brought back in line.
use runique::prelude::{HashSet, tracing};

use base_discord::{DiscordError, server_content::server};
use guild_temp_voice::{
    open::{self, TempChannel},
    writing::writes,
};

use super::roles::{Adjusted, align, following, reserved_role, set};
use crate::{
    around::Around,
    channel::{Category, OnDiscord, roles_let_in::roles_let_in},
    gathering, journal,
    panel::refresh,
    turns,
};

/// The channels of the server that follow their category.
fn followers(guild_id: &str) -> Vec<String> {
    let mut ids = open::ids_of(guild_id);
    ids.retain(|id| open::read(id).is_some_and(|open| open.write_mode.is_none()));
    ids
}

/// The channels of every category that has some, one category after the other.
pub async fn realign_server(around: &Around) {
    let categories: HashSet<String> = followers(&around.guild_id)
        .iter()
        .filter_map(|id| around.server().channel(id)?.parent_id())
        .map(str::to_string)
        .collect();
    for category_id in categories {
        realign(around, &category_id).await;
    }
}

/// The channels of a category that changed. One category at a time for all the servers:
/// fifteen channels make as many small steps, never a burst.
pub async fn realign(around: &Around, category_id: &str) {
    let asked = format!("{}:{category_id}", around.guild_id);
    let Some(waiting) = gathering::add("categories".to_string(), &asked) else {
        return;
    };
    for asked in waiting {
        let Some((guild_id, category_id)) = asked.split_once(':') else {
            continue;
        };
        let realigned = if guild_id == around.guild_id {
            realign_one(around, category_id).await
        } else {
            match Around::read(&around.engine, guild_id).await {
                Ok(Some(other)) => realign_one(&other, category_id).await,
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            }
        };
        if let Err(error) = realigned {
            tracing::warn!(%error, guild_id, category_id, "vocaux temporaires non réalignés sur leur catégorie");
        }
    }
}

async fn realign_one(around: &Around, category_id: &str) -> Result<(), DiscordError> {
    let guild_id = around.guild_id.as_str();
    let server = server::server(guild_id).await?;
    let listed = (*server).as_ref();
    // One just made may not be listed yet: reading it tells.
    let is_elsewhere = |id: &String| {
        let channel = listed.and_then(|server| server.channel(id));
        channel.is_some_and(|channel| channel.parent_id() != Some(category_id))
    };
    let mut channel_ids = followers(guild_id);
    channel_ids.retain(|id| !is_elsewhere(id));
    if channel_ids.is_empty() {
        return Ok(());
    }
    let Some(category) = Category::read(category_id).await? else {
        return Ok(());
    };

    let mut touched = Vec::new();
    let mut adjusted: Vec<Adjusted> = Vec::new();
    for channel_id in channel_ids {
        let changes = realign_channel(around, &category, &channel_id).await;
        let changes = changes.unwrap_or_else(|error| {
            tracing::warn!(%error, channel_id, "salon vocal non réaligné sur sa catégorie");
            Vec::new()
        });
        if changes.is_empty() {
            continue;
        }
        refresh::soon(&around.engine, guild_id, &channel_id);
        touched.push(channel_id);
        for change in changes {
            if !adjusted.iter().any(|known| known.id == change.id) {
                adjusted.push(change);
            }
        }
    }
    if !touched.is_empty() {
        journal::category_realigned(around, category_id, &touched, &adjusted).await;
    }
    Ok(())
}

async fn realign_channel(
    around: &Around,
    category: &Category,
    channel_id: &str,
) -> Result<Vec<Adjusted>, DiscordError> {
    let _turn = turns::wait_for_channel(channel_id).await;
    let open = open::read(channel_id).filter(|open| open.write_mode.is_none());
    let Some(open) = open else {
        return Ok(Vec::new());
    };
    match OnDiscord::read_in(category, &around.guild_id, channel_id).await? {
        Some(mut channel) => Ok(follow_category(around, &mut channel, &open).await),
        None => Ok(Vec::new()),
    }
}

/// Copies on the channel what its category says of writing, only where it differs.
async fn follow_category(
    around: &Around,
    channel: &mut OnDiscord,
    open: &TempChannel,
) -> Vec<Adjusted> {
    let mut adjusted = Vec::new();
    // The lock denies the writing too: it stays as it is.
    if !channel.rules.is_locked() {
        let before = writes(channel.rules.of_everyone());
        let after = writes(channel.everyone_in_category());
        adjusted.extend(set(channel, &around.guild_id, before, after).await);
    }
    let mut apart = roles_let_in(around, channel, open);
    apart.extend(reserved_role(around, &channel.id).await);
    let roles = following(around, channel, &apart);
    adjusted.extend(align(channel, &roles, true).await);
    adjusted
}
