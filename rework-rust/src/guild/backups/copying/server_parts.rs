//! The roles, the channels, the members and the emojis of a server, as a copy keeps
//! them.
use std::collections::HashMap;

use base_discord::{
    DiscordError,
    rights::reach::by_height,
    server_content::{
        channel_changes::{ChannelSettings, settings_of_all},
        channel_places::rank_of,
        expressions,
        server::{Role, Server, ask_members},
    },
};
use base_writing::{format::iso_date, sent_values::date_in};
use runique::prelude::serde_json::Value;

use crate::saved_server::{
    About, SavedChannel, SavedEmoji, SavedMember, SavedRole, SavedRule, SavedSticker,
};

/// All but the one everybody has.
pub(super) fn roles(server: &Server) -> Vec<SavedRole> {
    let mut roles: Vec<&Role> = server.roles.iter().collect();
    roles.sort_by(|a, b| by_height(a, b));
    let ranked = roles.into_iter().zip(0..);
    ranked
        .filter(|(role, _)| !server.is_everyone(role))
        .map(|(role, position)| SavedRole {
            id: role.id.clone(),
            name: role.name.clone(),
            color: role.color,
            hoist: role.hoist,
            position,
            permissions: role.permissions().to_string(),
            mentionable: role.mentionable,
            icon: role.icon.clone(),
            unicode_emoji: role.unicode_emoji.clone(),
        })
        .collect()
}

/// The threads still open are among them.
pub(super) async fn channels(server: &Server) -> Result<Vec<SavedChannel>, DiscordError> {
    let settings = settings_of_all(server.id()).await?;
    let mut settings: HashMap<String, ChannelSettings> = settings
        .into_iter()
        .map(|channel| (channel.id, channel.settings))
        .collect();
    let saved = server.channels.iter().map(|channel| {
        let set = settings.remove(&channel.id).unwrap_or_default();
        let rank = i64::try_from(rank_of(server, channel)).unwrap_or(0);
        SavedChannel {
            id: channel.id.clone(),
            name: channel.name.clone(),
            kind: channel.kind,
            parent_id: channel.parent_id().map(str::to_string),
            position: (!channel.is_thread()).then_some(rank),
            topic: set.topic,
            nsfw: set.is_for_adults,
            rate_limit_per_user: set.seconds_between_messages,
            bitrate: set.bitrate,
            user_limit: set.user_limit,
            permission_overwrites: set.rules.map(|rules| {
                let rules = rules.iter().map(|rule| {
                    let (allow, deny) = rule.permissions();
                    SavedRule {
                        id: rule.target_id().to_string(),
                        about: if rule.is_about_role() {
                            About::Role
                        } else {
                            About::Member
                        },
                        allow: allow.to_string(),
                        deny: deny.to_string(),
                    }
                });
                rules.collect()
            }),
        }
    });
    Ok(saved.collect())
}

pub(super) async fn members(guild_id: &str) -> Result<Vec<SavedMember>, DiscordError> {
    let members = ask_members(guild_id).await?;
    let saved = members.into_iter().map(|member| {
        let mut roles: Vec<String> = member.role_ids().map(str::to_string).collect();
        // The one everybody has goes by the identifier of the server.
        roles.push(guild_id.to_string());
        SavedMember {
            display_name: Some(member.shown_name().to_string()),
            roles,
            joined_at: member
                .joined_at
                .as_deref()
                .and_then(date_in)
                .map(|date| iso_date(&date)),
            nick: member.nick,
            id: member.user.id,
            username: member.user.username,
            discriminator: member.user.discriminator,
            avatar: member.user.avatar,
        }
    });
    Ok(saved.collect())
}

pub(super) async fn emojis(guild_id: &str) -> Result<Vec<SavedEmoji>, DiscordError> {
    let emojis = expressions::emojis(guild_id).await?;
    let saved = emojis.into_iter().map(|emoji| SavedEmoji {
        url: in_full_size(emoji.address()),
        id: emoji.id,
        name: emoji.name,
        animated: emoji.animated,
        available: Some(emoji.available),
    });
    Ok(saved.collect())
}

pub(super) async fn stickers(guild_id: &str) -> Result<Vec<SavedSticker>, DiscordError> {
    let stickers = expressions::stickers(guild_id).await?;
    let saved = stickers.into_iter().map(|sticker| SavedSticker {
        url: in_full_size(sticker.address()),
        id: sticker.id,
        name: sticker.name,
        description: sticker.description,
        tags: Value::String(sticker.tags),
        format: sticker.format_type,
    });
    Ok(saved.collect())
}

/// Without the size asked for, Discord gives the picture as it was sent.
fn in_full_size(address: String) -> String {
    match address.split_once('?') {
        Some((plain, _)) => plain.to_string(),
        None => address,
    }
}
