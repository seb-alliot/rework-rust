//! `/dashboard/{guild_id}/network`: the servers that share their data under a
//! main one.
use runique::prelude::*;

use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        form_choices::Choice,
        member_visit::Visit,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/integrations/server_network.html";
const PATH: &str = "/network";
/// What a network holds, before the bot says it.
const USUAL_SIZE: usize = 5;
const MAIN: &str = "PRIMARY";

const TEXTS: &[&str] = &[
    "a11y_network_link_server",
    "a11y_network_name",
    "common_retry",
    "da_admin_only_title",
    "nav_network",
    "network_attach",
    "network_create",
    "network_default_name",
    "network_load_failed",
    "network_name_ph",
    "network_pick_server",
    "network_primary_only",
];

/// `/billing/network`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    can_edit: bool,
    network: Option<Network>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Network {
    name: String,
    max_guilds: usize,
    members: Vec<Attached>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attached {
    guild_id: String,
    name: String,
    icon_url: Option<String>,
    role: String,
}

/// What `pages/dashboard/integrations/server_network.html` shows.
#[derive(Serialize)]
struct NetworkPage {
    description: String,
    /// The bot keeps the network to the administrators.
    is_closed: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    /// `None` before the server has one.
    group: Option<Group>,
}

#[derive(Serialize)]
struct Group {
    name: String,
    count: String,
    servers: Vec<Row>,
    can_edit: bool,
    /// The member's other servers; empty once the network is full.
    others: Vec<Choice>,
    attached: String,
    kept: String,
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
}

#[derive(Serialize)]
struct Removal {
    label: String,
    /// Asked first, for the server the member is on.
    question: String,
}

pub async fn network(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let may_open = visit.member.access.can_manage_settings();
    let answer = async {
        if may_open {
            visit.ask_bot::<Answer>("/billing/network").await
        } else {
            None
        }
    };
    let (shell, answer) = tokio::join!(page_frame::load(&engine, &visit.member, PATH), answer);
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let size = answer
        .as_ref()
        .and_then(|answer| answer.network.as_ref())
        .map_or(USUAL_SIZE, |network| network.max_guilds);
    let page = NetworkPage {
        description: text_with("network_intro", &[("max", &size.to_string())]),
        is_closed: !may_open,
        content: answer.map(|answer| Content {
            group: answer
                .network
                .map(|network| Group::of(network, answer.can_edit, &shell, visit.guild_id())),
        }),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "network", &page).await)
}

impl Group {
    fn of(network: Network, can_edit: bool, shell: &Shell, guild_id: &str) -> Self {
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
            // `actions.js` puts there what the bot answers.
            attached: text_with(
                "toast_network_merged_combined",
                &[("moved", "{merge.moved}"), ("combined", "{merge.combined}")],
            ),
            kept: text_with("toast_network_kept", &[("count", "{merge.kept.length}")]),
            servers: network
                .members
                .into_iter()
                .map(|server| Row::of(server, can_edit, guild_id))
                .collect(),
            name: network.name,
        }
    }
}

impl Row {
    fn of(server: Attached, can_edit: bool, guild_id: &str) -> Self {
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
        }
    }
}
