//! What a server has on Discord: its channels, its roles, the member.
use std::cmp::Reverse;

use runique::prelude::serde_json::{Value, json};

use base::{
    common::writing::format::name_sort_key,
    discord::server_content::{
        channel_lists as channels,
        server::{Member, Server},
    },
};

/// The channels and roles to choose from; empty without the server.
pub fn lists(server: Option<&Server>) -> Value {
    let mut roles: Vec<_> = server
        .iter()
        .flat_map(|server| {
            server
                .roles
                .iter()
                .filter(|role| !server.is_everyone(role) && !role.managed)
        })
        .collect();
    roles.sort_by_cached_key(|role| (Reverse(role.position), name_sort_key(&role.name)));
    let roles: Vec<_> = roles
        .into_iter()
        .map(|role| {
            json!({
                "id": role.id,
                "name": role.name,
                "mention": format!("<@&{}>", role.id),
                "permissions": role.permission_names(),
                "position": role.position,
                "color": format!("#{:06x}", role.color),
            })
        })
        .collect();

    json!({
        "discordChannels": server.map(channels::writable).unwrap_or_default(),
        "discordVoiceChannels": server.map(channels::voice).unwrap_or_default(),
        "discordCategories": server.map(channels::categories).unwrap_or_default(),
        "discordRoles": roles,
    })
}

/// The member on the server.
pub fn member(server: &Server, member: &Member) -> Value {
    let roles: Vec<_> = server
        .roles_of(member)
        .map(|role| {
            json!({
                "id": role.id,
                "name": role.name,
                "position": role.position,
                "managed": role.managed,
            })
        })
        .collect();
    json!({ "id": member.id(), "nickname": member.nick, "roles": roles })
}
