//! One bridge between channels, and what every change of it needs.
use runique::prelude::*;
use runique::{
    prelude::serde_json::{Value, json},
    translation::t,
    utils::aliases::ADb,
};

use super::{ListedBridge, group, linked, servers_of, traffic::shown_member};
use base_cache::shared_with_bot::forget_key;
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_channels::channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode};

pub(crate) struct Bridge {
    pub(super) group: group::Model,
    /// Its channels, from the first one linked.
    pub(super) members: Vec<linked::Model>,
}

pub(crate) fn bad_request(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

pub(super) fn not_found(key: &str) -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t(key))
}

impl Bridge {
    pub(super) async fn read(db: &ADb, id: &str) -> Result<Option<Self>, DbErr> {
        let Some(group) = search!(group::Entity => Id eq id).first(db).await? else {
            return Ok(None);
        };
        let members = search!(linked::Entity => GroupId eq id, asc CreatedAt)
            .all(db)
            .await?;
        Ok(Some(Self { group, members }))
    }

    /// The bridge `id`, when the server takes part in it.
    pub(crate) async fn of_server(db: &ADb, id: &str, guild_id: &str) -> Result<Self, Failure> {
        Self::read(db, id)
            .await?
            .filter(|bridge| {
                let mut members = bridge.members.iter();
                members.any(|member| member.guild_id == guild_id)
            })
            .ok_or_else(|| not_found("api.bridge_not_found"))
    }

    pub(super) fn member(&self, id: &str) -> Result<&linked::Model, Failure> {
        let found = self.members.iter().find(|member| member.id == id);
        found.ok_or_else(|| not_found("api.bridge_channel_not_found"))
    }

    /// Has the bot read the bridges of these channels again at their next message.
    pub(super) async fn forget(&self, engine: &AEngine) {
        for member in &self.members {
            let (guild_id, channel_id) = (&member.guild_id, &member.channel_id);
            forget_key(
                engine,
                &format!("channellinkgroups:{guild_id}:{channel_id}"),
            )
            .await;
        }
    }

    /// As the pages of the server `guild_id` read it.
    pub(super) async fn shown(&self, guild_id: &str) -> Result<Value, Failure> {
        let servers = servers_of(&self.members).await;
        let members: Vec<_> = self
            .members
            .iter()
            .map(|member| shown_member(&self.group, member, guild_id, &servers))
            .collect();
        Ok(json!(ListedBridge::new(&self.group, &members)))
    }
}

/// Which way messages go through a channel, both when nothing known is sent.
pub(super) fn mode_in(sent: Option<&Value>, usual: ChannelLinkMemberMode) -> ChannelLinkMemberMode {
    match sent.and_then(Value::as_str) {
        Some("BOTH") => ChannelLinkMemberMode::Both,
        Some("SEND_ONLY") => ChannelLinkMemberMode::SendOnly,
        Some("RECEIVE_ONLY") => ChannelLinkMemberMode::ReceiveOnly,
        _ => usual,
    }
}

/// Under the name of who wrote it, unless the bot is asked to sign.
pub(super) fn relay_mode_in(sent: Option<&Value>) -> ChannelLinkRelayMode {
    match sent.and_then(Value::as_str) {
        Some("EMBED") => ChannelLinkRelayMode::Embed,
        _ => ChannelLinkRelayMode::Webhook,
    }
}

/// Refuses a server the member doesn't administer on Discord, under `not_admin`; one
/// without the bot under `absent`, when that is told apart.
pub(super) async fn check_administers(
    guild_id: &str,
    user_id: &str,
    absent: Option<&str>,
    not_admin: &str,
) -> Result<(), Failure> {
    let not_admin = || Failure::refused(StatusCode::FORBIDDEN, &t(not_admin));
    let is_absent = || absent.map_or_else(not_admin, bad_request);
    if !is_discord_id(guild_id) {
        return Err(is_absent());
    }
    // Asked first: Discord tells nothing of the members of a server without the bot.
    let server = server::server(guild_id).await?;
    let Some(server) = &*server else {
        return Err(is_absent());
    };
    let member = server::member(guild_id, user_id).await?;
    if (*member)
        .as_ref()
        .is_some_and(|member| server.is_admin(member))
    {
        Ok(())
    } else {
        Err(not_admin())
    }
}
