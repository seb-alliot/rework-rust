//! The channels and the roles of the server, for the member to pick from.
use std::cmp::Reverse;

use runique::prelude::serde_json::Value;

use super::member_visit::Visit;
use base_discord::server_content::{
    channel_lists as channels,
    server::{self, Role, Server},
};
use base_writing::format::name_sort_key;
use tools::forms::form_choices::Choice;

/// The channels the bot may write in; `None` when Discord doesn't answer.
pub async fn writable_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    Some(named(&channels::writable(server), "#").collect())
}

/// The channels a thread or a message of the bot can be pinned in: written ones,
/// announcements included; `None` when Discord doesn't answer.
pub async fn text_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    let channels: Vec<Value> = channels::writable(server)
        .into_iter()
        .filter(|channel| matches!(channel["type"].as_str(), Some("text" | "announcement")))
        .collect();
    Some(named(&channels, "#").collect())
}

/// The channels members talk in; `None` when Discord doesn't answer.
pub async fn voice_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    Some(named(&channels::voice(server), "🔊 ").collect())
}

/// The channels the bot may write in, and the categories.
#[derive(Default)]
pub struct Places {
    pub channels: Vec<Choice>,
    pub categories: Vec<Choice>,
}

/// `None` when Discord doesn't answer.
pub async fn places(visit: &Visit) -> Option<Places> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    Some(Places {
        channels: named(&channels::writable(server), "#").collect(),
        categories: named(&channels::categories(server), "📁 ").collect(),
    })
}

/// The categories, then the channels; `None` when Discord doesn't answer.
pub async fn categories_and_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let Places {
        channels,
        categories,
    } = places(visit).await?;
    Some(categories.into_iter().chain(channels).collect())
}

fn named(channels: &[Value], mark: &str) -> impl Iterator<Item = Choice> {
    let text_of = |channel: &Value, key: &str| {
        channel
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    channels.iter().map(move |channel| Choice {
        id: text_of(channel, "id"),
        name: format!("{mark}{}", text_of(channel, "name")),
    })
}

/// The roles a member may be given, the highest first: neither the one everybody has nor
/// those of an integration, as the bot's `discordRoles`.
pub fn roles_to_give(server: &Server) -> Vec<&Role> {
    let roles = server.roles.iter();
    let mut roles: Vec<&Role> = roles
        .filter(|role| !server.is_everyone(role) && !role.managed)
        .collect();
    roles.sort_by_cached_key(|role| (Reverse(role.position), name_sort_key(&role.name)));
    roles
}

/// The server's roles, the highest first; `None` when Discord doesn't answer.
pub async fn roles(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    let mut roles: Vec<_> = server
        .roles
        .iter()
        .filter(|role| !server.is_everyone(role))
        .collect();
    roles.sort_by_key(|role| Reverse(role.position));
    let choices = roles.into_iter().map(|role| Choice {
        id: role.id.clone(),
        name: format!("@{}", role.name),
    });
    Some(choices.collect())
}
