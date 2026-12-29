//! The channels of a copy: those still there take back what they were, the others are
//! made again with their rules.
use runique::prelude::tracing;

use base_discord::{
    DiscordError,
    requests::changes::Target,
    server_content::{
        channel_changes::{ChannelSettings, create, edit},
        channel_rules::NewRule,
        server::{Server, ask_server, kind},
    },
};

use super::new_ids::NewIds;
use crate::saved_server::{About, SavedChannel, SavedRule, SavedServer};

/// A channel of the server while the copy is put back.
struct There {
    id: String,
    name: String,
    kind: u8,
    parent_id: Option<String>,
}

pub(super) async fn put_back(guild_id: &str, saved: &SavedServer, ids: &mut NewIds) {
    // Read again: the rules name roles that were perhaps just made.
    let server = match ask_server(guild_id).await {
        Ok(Some(server)) => server,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, guild_id, "salons illisibles, non restaurés");
            return;
        }
    };
    let there = server.channels.iter().map(|channel| There {
        id: channel.id.clone(),
        name: channel.name.clone(),
        kind: channel.kind,
        parent_id: channel.parent_id().map(str::to_string),
    });
    let mut there: Vec<There> = there.collect();
    // A name alone never takes a channel the copy knows by its identifier, nor one
    // already given to another.
    let mut taken = saved.channel_ids();

    for channel in in_order(&saved.channels) {
        if channel.is_hidden() {
            if there.iter().any(|known| known.id == channel.id) {
                ids.add(&channel.id, &channel.id);
            }
            continue;
        }
        let parent = channel.parent_id.as_deref().and_then(|id| ids.get(id));
        let parent = parent.map(str::to_string);
        let same = there.iter().find(|known| known.id == channel.id);
        let found = same.or_else(|| {
            there.iter().find(|known| {
                !taken.contains(&known.id)
                    && known.name == channel.name
                    && known.kind == channel.kind
                    && known.parent_id == parent
            })
        });
        let settings = settings_of(channel, parent.clone());
        let done = if let Some(found) = found {
            taken.insert(found.id.clone());
            ids.add(&channel.id, &found.id);
            edit(&found.id, &settings, "").await
        } else {
            match make(guild_id, &server, channel, settings, ids).await {
                Ok(id) => {
                    ids.add(&channel.id, &id);
                    taken.insert(id.clone());
                    there.push(There {
                        id,
                        name: channel.name.clone(),
                        kind: channel.kind,
                        parent_id: parent,
                    });
                    Ok(())
                }
                Err(error) => Err(error),
            }
        };
        if let Err(error) = done {
            tracing::warn!(%error, guild_id, channel = channel.name, "salon non restauré");
        }
    }
}

/// By place, the categories first: the others go under them.
fn in_order(saved: &[SavedChannel]) -> Vec<&SavedChannel> {
    let mut channels: Vec<&SavedChannel> = saved.iter().collect();
    channels.sort_by_key(|channel| {
        let is_under = channel.kind != kind::CATEGORY;
        (is_under, channel.position.unwrap_or(0))
    });
    channels
}

/// What is empty in the copy stays as it is on the server.
fn settings_of(channel: &SavedChannel, parent_id: Option<String>) -> ChannelSettings {
    let above_zero = |number: Option<u32>| number.filter(|number| *number > 0);
    ChannelSettings {
        name: Some(channel.name.clone()),
        topic: channel.topic.clone().filter(|topic| !topic.is_empty()),
        is_for_adults: channel.nsfw,
        seconds_between_messages: above_zero(channel.rate_limit_per_user),
        bitrate: above_zero(channel.bitrate),
        user_limit: above_zero(channel.user_limit),
        parent_id,
        ..ChannelSettings::default()
    }
}

/// Its rules come with it: made without them, a private channel would be open to
/// everybody.
async fn make(
    guild_id: &str,
    server: &Server,
    channel: &SavedChannel,
    settings: ChannelSettings,
    ids: &NewIds,
) -> Result<String, DiscordError> {
    let rules = channel.permission_overwrites.as_ref().map(|rules| {
        let rules = rules.iter().filter_map(|rule| rule_now(server, rule, ids));
        rules.collect()
    });
    let settings = ChannelSettings {
        kind: Some(channel.kind),
        position: channel.position,
        rules,
        ..settings
    };
    Ok(create(guild_id, &settings, "").await?.id)
}

/// The rule about the role or the member of now; `None` about a role that is gone, or
/// when it can't be read.
fn rule_now(server: &Server, rule: &SavedRule, ids: &NewIds) -> Option<NewRule> {
    let (allow, deny) = (
        rule.allow.parse::<u128>().ok()?,
        rule.deny.parse::<u128>().ok()?,
    );
    let target = match rule.about {
        About::Role => {
            let id = ids.now(&rule.id);
            server.roles.iter().find(|role| role.id == id)?;
            Target::Role(id)
        }
        About::Member => Target::Member(&rule.id),
    };
    Some(NewRule::new(target, allow, deny))
}
