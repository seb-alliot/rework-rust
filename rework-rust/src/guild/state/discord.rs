//! What a server has on Discord: its channels, its roles, the member.
use std::cmp::Reverse;

use runique::prelude::Serialize;

use base_discord::server_content::{
    channel_lists::{Listed, category_channels, voice_channels, writable_channels},
    server::{Member, Role, Server},
};
use base_writing::format::name_sort_key;

/// The channels and roles to choose from; empty without the server.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lists<'a> {
    discord_channels: Vec<Listed<'a>>,
    discord_voice_channels: Vec<Listed<'a>>,
    discord_categories: Vec<Listed<'a>>,
    discord_roles: Vec<ListedRole<'a>>,
}

/// A role to choose.
#[derive(Serialize)]
struct ListedRole<'a> {
    id: &'a str,
    name: &'a str,
    mention: String,
    permissions: Vec<&'static str>,
    position: i64,
    color: String,
}

impl<'a> From<&'a Role> for ListedRole<'a> {
    fn from(role: &'a Role) -> Self {
        Self {
            id: &role.id,
            name: &role.name,
            mention: format!("<@&{}>", role.id),
            permissions: role.permission_names(),
            position: role.position,
            color: format!("#{:06x}", role.color),
        }
    }
}

impl<'a> Lists<'a> {
    pub fn of(server: &'a Server) -> Self {
        let mut roles: Vec<&Role> = server
            .roles
            .iter()
            .filter(|role| !server.is_everyone(role) && !role.managed)
            .collect();
        roles.sort_by_cached_key(|role| (Reverse(role.position), name_sort_key(&role.name)));
        Self {
            discord_channels: writable_channels(server),
            discord_voice_channels: voice_channels(server),
            discord_categories: category_channels(server),
            discord_roles: roles.into_iter().map(ListedRole::from).collect(),
        }
    }
}

/// The member on the server.
#[derive(Serialize)]
pub struct ShownMember<'a> {
    id: &'a str,
    nickname: Option<&'a str>,
    roles: Vec<HeldRole<'a>>,
}

/// A role the member has.
#[derive(Serialize)]
struct HeldRole<'a> {
    id: &'a str,
    name: &'a str,
    position: i64,
    managed: bool,
}

impl<'a> ShownMember<'a> {
    pub fn of(server: &'a Server, member: &'a Member) -> Self {
        let roles = server.roles_of(member).map(|role| HeldRole {
            id: &role.id,
            name: &role.name,
            position: role.position,
            managed: role.managed,
        });
        Self {
            id: member.id(),
            nickname: member.nick.as_deref(),
            roles: roles.collect(),
        }
    }
}
