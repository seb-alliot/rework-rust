//! The channels the announcements go through: the source, in French and in
//! English, and the one of each server.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::answers::{Channel, Server, Servers, Source};
use crate::pages::{
    administration::{figures::discord_image, searched_list::ListTools},
    dashboard::shared::translated_texts::text,
};

/// The channels others can follow, as Discord numbers them.
const ANNOUNCEMENT_CHANNEL: i64 = 5;
/// The rows still to set up.
const TO_SET_UP: &str = "todo";

#[derive(Serialize)]
pub struct Channels {
    /// Why the servers couldn't be read.
    failure: Option<String>,
    sources: Sources,
    tools: ListTools,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Sources {
    servers: Vec<Choice>,
    fr: Chosen,
    en: Chosen,
}

/// What is chosen as a source; both are empty without one.
#[derive(Default, Serialize)]
struct Chosen {
    server: String,
    channel: String,
    /// Those of the server chosen.
    channels: Vec<Choice>,
}

#[derive(Clone, Serialize)]
pub struct Choice {
    id: String,
    name: String,
}

/// A server and the channel it gets the announcements in.
#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    icon: Option<String>,
    words: String,
    states: &'static str,
    status: String,
    tone: &'static str,
    chosen: String,
    /// The one chosen isn't there any more.
    is_missing: bool,
    channels: Vec<Choice>,
    /// Whether it can follow the source.
    may_follow: bool,
}

impl Choice {
    /// `#général · Accueil`
    fn of(channel: &Channel) -> Self {
        let name = &channel.name;
        let category = channel.category.as_deref().filter(|name| !name.is_empty());
        Self {
            id: channel.id.clone(),
            name: match category {
                Some(category) => format!("#{name} · {category}"),
                None => format!("#{name}"),
            },
        }
    }
}

fn announcement_channels(server: &Server) -> Vec<Choice> {
    server
        .channels
        .iter()
        .filter(|channel| channel.kind == Some(ANNOUNCEMENT_CHANNEL))
        .map(Choice::of)
        .collect()
}

/// The announcement channels of each server, for the script to list them.
pub fn followable(servers: &[Server]) -> BTreeMap<String, Vec<Choice>> {
    servers
        .iter()
        .map(|server| (server.id.clone(), announcement_channels(server)))
        .filter(|(_, channels)| !channels.is_empty())
        .collect()
}

impl Chosen {
    fn of(source: Option<&Source>, servers: &[Server]) -> Self {
        let Some(source) = source else {
            return Self::default();
        };
        let server = servers.iter().find(|server| server.id == source.guild_id);
        Self {
            server: source.guild_id.clone(),
            channel: source.channel_id.clone(),
            channels: server.map(announcement_channels).unwrap_or_default(),
        }
    }
}

impl Channels {
    pub fn of(read: &Servers, failure: Option<String>) -> Self {
        let servers = &read.guilds;
        let source = read.source_channel.as_ref();
        let rows: Vec<Row> = servers
            .iter()
            .map(|server| Row::of(server, source))
            .collect();
        Self {
            failure,
            sources: Sources {
                servers: servers
                    .iter()
                    .map(|server| Choice {
                        id: server.id.clone(),
                        name: server.name.clone(),
                    })
                    .collect(),
                fr: Chosen::of(source, servers),
                en: Chosen::of(read.source_channel_en.as_ref(), servers),
            },
            tools: ListTools::of(
                "cns_bc_srv_search",
                ("cns_result_one", "cns_result_many"),
                &[
                    (TO_SET_UP, "cns_bc_srv_todo", to_set_up(&rows)),
                    ("", "cns_filter_all", rows.len()),
                ],
            ),
            rows,
        }
    }

    pub fn to_set_up(&self) -> usize {
        to_set_up(&self.rows)
    }
}

fn to_set_up(rows: &[Row]) -> usize {
    Iterator::count(rows.iter().filter(|row| row.states == TO_SET_UP))
}

impl Row {
    fn of(server: &Server, source: Option<&Source>) -> Self {
        let is_source = source.is_some_and(|source| source.guild_id == server.id);
        let status = server.channel_status.as_str();
        let (said, tone) = match status {
            _ if is_source => ("cns_bc_srv_source", "info"),
            "OK" => ("cbx_configured", "success"),
            "MISSING" => ("e1_tickets_status_orphaned", "danger"),
            _ => ("cns_bc_not_configured", "warning"),
        };
        Self {
            words: format!("{} {}", server.name, server.id),
            states: if is_source || status == "OK" {
                ""
            } else {
                TO_SET_UP
            },
            status: text(said),
            tone,
            chosen: server.broadcast_channel_id.clone().unwrap_or_default(),
            is_missing: status == "MISSING",
            channels: server.channels.iter().map(Choice::of).collect(),
            may_follow: source.is_some() && !is_source,
            icon: discord_image(server.icon.as_deref()),
            id: server.id.clone(),
            name: server.name.clone(),
        }
    }
}
