//! The servers under their main one.
use runique::prelude::*;

use super::{
    synced_groups::{STAFF, SyncedGroup, synced_groups},
    teams::TEAMS_PATH,
};
use dashboard_frame::layout::page_frame::Shell;
use tools::{
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// What a network holds, before the bot says it.
pub(super) const USUAL_SIZE: usize = 5;

const MAIN: &str = "PRIMARY";

/// `/billing/network`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) can_edit: bool,
    pub(super) network: Option<Network>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Network {
    name: String,
    pub(super) max_guilds: usize,
    members: Vec<Attached>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Attached {
    guild_id: String,
    name: String,
    icon_url: Option<String>,
    role: String,
    local_groups: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct Content {
    /// `None` before the server has one.
    pub(super) group: Option<Group>,
}

#[derive(Serialize)]
pub(super) struct Group {
    name: String,
    count: String,
    servers: Vec<Row>,
    pub(super) can_edit: bool,
    /// The member's other servers; empty once the network is full.
    others: Vec<Choice>,
    /// The servers whose team is managed from here, once one has its own.
    teams: Vec<Choice>,
    teams_address: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    icon_url: Option<String>,
    role: String,
    is_main: bool,
    /// `None` when the member can't take it out.
    removal: Option<Removal>,
    /// What it shares; empty when the member can't change it.
    groups: Vec<SyncedGroup>,
}

#[derive(Serialize)]
struct Removal {
    label: String,
    /// Asked first, for the server the member is on.
    question: String,
}

impl Group {
    pub(super) fn of(network: Network, can_edit: bool, shell: &Shell, guild_id: &str) -> Self {
        let has_room = network.members.len() < network.max_guilds;
        let is_in = |id: &str| network.members.iter().any(|server| server.guild_id == id);
        Self {
            count: text_with(
                "network_count",
                &[
                    ("count", &network.members.len().to_string()),
                    ("max", &network.max_guilds.to_string()),
                ],
            ),
            others: shell
                .guilds
                .iter()
                .filter(|guild| can_edit && has_room && !is_in(&guild.id))
                .map(|guild| Choice {
                    id: guild.id.clone(),
                    name: guild.name.clone(),
                })
                .collect(),
            can_edit,
            teams: if can_edit {
                teams_of(&network.members)
            } else {
                Vec::new()
            },
            teams_address: link_to(guild_id, TEAMS_PATH),
            servers: network
                .members
                .into_iter()
                .map(|server| Row::of(server, can_edit, guild_id))
                .collect(),
            name: network.name,
        }
    }
}

/// The main server and those with their own team; none when they all share it.
fn teams_of(servers: &[Attached]) -> Vec<Choice> {
    let has_own = |server: &Attached| server.local_groups.iter().any(|group| group == STAFF);
    if !servers.iter().any(has_own) {
        return Vec::new();
    }
    servers
        .iter()
        .filter(|server| server.role == MAIN || has_own(server))
        .map(|server| Choice {
            id: server.guild_id.clone(),
            name: server.name.clone(),
        })
        .collect()
}

impl Row {
    pub(super) fn of(server: Attached, can_edit: bool, guild_id: &str) -> Self {
        let is_main = server.role == MAIN;
        let is_here = server.guild_id == guild_id;
        let removal = (!is_main && (can_edit || is_here)).then(|| {
            if is_here {
                Removal {
                    label: text("network_leave"),
                    question: format!(
                        "{}\n\n{}",
                        text("network_leave_title"),
                        text("network_leave_desc")
                    ),
                }
            } else {
                Removal {
                    label: text("ba_remove"),
                    question: String::new(),
                }
            }
        });
        let groups = if can_edit && !is_main {
            synced_groups(&server.local_groups)
        } else {
            Vec::new()
        };
        Self {
            id: server.guild_id,
            name: server.name,
            icon_url: server.icon_url,
            role: text(if is_main {
                "home_main_label"
            } else {
                "network_attached"
            }),
            is_main,
            removal,
            groups,
        }
    }
}
