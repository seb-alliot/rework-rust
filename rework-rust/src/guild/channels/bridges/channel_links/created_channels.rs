//! The channels created on other servers for a new bridge.
use runique::prelude::*;

use super::bridge::bad_request;
use base_discord::{
    requests::changes::Target,
    rights::permissions::VIEW_CHANNEL,
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        server::{self, bot_id, kind},
    },
};
use base_web::response::Failure;
use entities_channels::channel_link_group_member::ChannelLinkMemberMode;

/// A channel to link.
pub(super) struct End {
    pub(super) guild_id: String,
    pub(super) channel_id: String,
    pub(super) mode: ChannelLinkMemberMode,
}

/// What is asked of another server: `None` for a channel to create.
pub(super) struct Wanted {
    pub(super) guild_id: String,
    pub(super) channel_id: Option<String>,
    pub(super) mode: ChannelLinkMemberMode,
}

/// Creates the channels asked for, under the name of `source`. One that everybody
/// doesn't see there stays hidden here: the administrators open it to who they want.
pub(super) async fn create_channels(
    source: &End,
    wanted: Vec<Wanted>,
    created: &mut Vec<String>,
) -> Result<Vec<End>, Failure> {
    let server = server::server(&source.guild_id).await?;
    let known = (*server)
        .as_ref()
        .and_then(|server| Some((server, server.channel(&source.channel_id)?)));
    let name = known.map_or("pont-kotbo", |(_, channel)| channel.name.as_str());
    let is_open = known.is_some_and(|(server, channel)| server.is_open(channel));

    let mut ends = Vec::with_capacity(wanted.len());
    for Wanted {
        guild_id,
        channel_id,
        mode,
    } in wanted
    {
        let channel_id = match channel_id {
            Some(channel_id) => channel_id,
            None => {
                let rules = if is_open {
                    Vec::new()
                } else {
                    vec![
                        NewRule::new(Target::Role(&guild_id), 0, VIEW_CHANNEL),
                        NewRule::new(Target::Member(&bot_id().await?), VIEW_CHANNEL, 0),
                    ]
                };
                let settings = ChannelSettings {
                    name: Some(name.to_string()),
                    kind: Some(kind::TEXT),
                    rules: Some(rules),
                    ..Default::default()
                };
                let reason = "Kotbo Link: salon créé pour le pont";
                let made = channel_changes::create(&guild_id, &settings, reason).await;
                let made = made.map_err(|error| {
                    tracing::warn!(%error, %guild_id, "salon d'un pont impossible à créer");
                    bad_request("api.bridge_channel_not_created")
                })?;
                created.push(made.id.clone());
                made.id
            }
        };
        ends.push(End {
            guild_id,
            channel_id,
            mode,
        });
    }
    Ok(ends)
}

/// Takes back the channels created for a bridge that won't be.
pub(super) async fn undo(created: &[String]) {
    for channel_id in created {
        let reason = "Kotbo Link: création du pont annulée";
        if let Err(error) = channel_changes::remove(channel_id, reason).await {
            tracing::warn!(%error, %channel_id, "salon d'un pont annulé non supprimé");
        }
    }
}
