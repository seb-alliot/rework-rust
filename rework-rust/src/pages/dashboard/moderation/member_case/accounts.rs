//! Who the member talks with and their accounts elsewhere, the accounts linked to
//! theirs, and their applications to the staff.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Case,
    said::{counting, day},
};
use crate::pages::dashboard::{
    moderation::member_sheet::case_file::Graph,
    shared::{
        initial_avatars::DISCORD_IMAGES, local_dates::LocalDate, page_links::link_to,
        shown_members::ShownMember, translated_texts::text_with,
    },
};

/// The tab « Connexions ».
#[derive(Serialize)]
pub struct Relations {
    description: String,
    /// The graph and where the file of each member is, for `interaction_tree.js`.
    graph: Graph,
    /// `/dashboard/{guild_id}/members/`: `{id}/case` goes after it.
    members: String,
    members_text: String,
    connections: Vec<Connected>,
}

#[derive(Serialize)]
struct Connected {
    name: String,
    kind: String,
    icon: &'static str,
}

impl Relations {
    pub fn of(case: &Case<'_>) -> Self {
        let known = &case.file.interaction_graph;
        let others = known.nodes.len() as i64 - 1;
        let graph = Graph {
            nodes: known
                .nodes
                .iter()
                .cloned()
                .map(|mut node| {
                    node.avatar = node.avatar.filter(|url| url.starts_with(DISCORD_IMAGES));
                    node
                })
                .collect(),
            edges: known.edges.clone(),
        };
        Self {
            description: text_with("mcm_top_contacts", &[("count", &others.max(0).to_string())]),
            graph,
            members: link_to(case.visit.guild_id(), "/members/"),
            members_text: text_with(
                "d6_it_members_connections",
                &[("members", &known.nodes.len().to_string())],
            ),
            connections: case
                .file
                .connections
                .iter()
                .map(|connection| Connected {
                    name: connection.name.clone(),
                    kind: connection.kind.clone(),
                    icon: icon_of(&connection.kind),
                })
                .collect(),
        }
    }
}

fn icon_of(kind: &str) -> &'static str {
    match kind.to_lowercase().as_str() {
        "youtube" => "youtube",
        "twitch" => "twitch",
        "github" => "github",
        "twitter" | "x" => "at-sign",
        "spotify" => "headphones",
        "steam" | "playstation" | "xbox" | "battlenet" | "epicgames" | "riotgames" => "gamepad-2",
        "reddit" => "message-square",
        "instagram" => "camera",
        "facebook" => "users",
        "tiktok" => "play",
        _ => "link",
    }
}

/// The tab « Candidatures ».
#[derive(Serialize)]
pub struct Applications {
    sent: Vec<Sent>,
    recruitment: String,
}

#[derive(Serialize)]
struct Sent {
    date: LocalDate,
    status: String,
    is_approved: bool,
    oral: Option<String>,
    notes: Option<String>,
}

impl Applications {
    pub fn of(case: &Case<'_>) -> Self {
        let written =
            |value: &Option<String>| value.clone().filter(|value| !value.trim().is_empty());
        Self {
            recruitment: link_to(case.visit.guild_id(), "/recruitment"),
            sent: case
                .file
                .candidatures
                .iter()
                .map(|sent| Sent {
                    date: day(Some(&sent.created_at), case.zone),
                    is_approved: sent.status == "APPROVED",
                    status: sent.status.clone(),
                    oral: written(&sent.oral_result),
                    notes: written(&sent.notes),
                })
                .collect(),
        }
    }
}

/// The tab « Comptes liés ».
#[derive(Serialize)]
pub struct LinkedAccounts {
    /// `POST …`: links an account to theirs.
    links: String,
    elsewhere: Option<Elsewhere>,
    accounts: Vec<Linked>,
}

/// The accounts linked to theirs on other servers of the bot.
#[derive(Serialize)]
struct Elsewhere {
    description: String,
    suggestions: Vec<Suggested>,
}

#[derive(Serialize)]
struct Suggested {
    member: ShownMember,
    servers: String,
    is_absent: bool,
    on: Vec<LinkedOn>,
    score: String,
    /// What links it here too; `None` when it is already.
    body: Option<String>,
}

#[derive(Serialize)]
struct LinkedOn {
    server: String,
    is_validated: bool,
    is_manual: bool,
    reason: String,
}

#[derive(Serialize)]
struct Linked {
    member: ShownMember,
    status: String,
    is_validated: bool,
    about: String,
    /// `DELETE …`, for an administrator.
    unlinks: Option<String>,
}

impl LinkedAccounts {
    pub fn of(case: &Case<'_>) -> Self {
        let address = format!("{}/members/{}/link", case.api(), case.id);
        let may_unlink = case.may_moderate && case.visit.member.access.can_manage_settings();
        Self {
            links: format!("POST {address}"),
            elsewhere: Elsewhere::of(case),
            accounts: case
                .file
                .linked_accounts
                .iter()
                .map(|account| Linked {
                    member: shown(
                        case,
                        &account.user_id,
                        account.user_tag.as_deref(),
                        account.avatar_url.as_deref(),
                    ),
                    is_validated: account.status == "VALIDATED",
                    status: account.status.clone(),
                    about: format!("{} · {}", account.kind, account.user_id),
                    unlinks: may_unlink.then(|| format!("DELETE {address}/{}", account.user_id)),
                })
                .collect(),
        }
    }
}

/// Leads to their detailed file rather than to their sheet.
fn shown(case: &Case<'_>, id: &str, name: Option<&str>, avatar: Option<&str>) -> ShownMember {
    ShownMember {
        file: Some(case.case_of(id)),
        ..case.files.show(id, name, avatar)
    }
}

impl Elsewhere {
    fn of(case: &Case<'_>) -> Option<Self> {
        let known = &case.file.cross_server_links;
        if !known.enabled || known.suggestions.is_empty() {
            return None;
        }
        let suggested = known.suggestions.iter().map(|link| {
            let servers: Vec<&str> = link
                .guilds
                .iter()
                .map(|guild| guild.guild_name.as_str())
                .collect();
            let unknown = text_with("mcm_xlink_unknown_user", &[("id", &link.user_id)]);
            Suggested {
                member: shown(
                    case,
                    &link.user_id,
                    Some(link.user_tag.as_deref().unwrap_or(&unknown)),
                    link.avatar_url.as_deref(),
                ),
                servers: counting(
                    link.server_count,
                    "mcm_xlink_servers_one",
                    "mcm_xlink_servers_other",
                ),
                is_absent: !link.present_on_guild,
                on: link
                    .guilds
                    .iter()
                    .map(|guild| LinkedOn {
                        server: guild.guild_name.clone(),
                        is_validated: guild.status == "VALIDATED",
                        is_manual: guild.kind == "MANUAL",
                        reason: guild.reason.clone().unwrap_or_default(),
                    })
                    .collect(),
                score: text_with("mcm_xlink_score", &[("score", &link.score.to_string())]),
                // The reason says where the link comes from.
                body: (!link.already_linked_here).then(|| {
                    let reason = text_with(
                        "mcm_xlink_apply_reason",
                        &[
                            ("count", &link.server_count.to_string()),
                            ("servers", &servers.join(", ")),
                        ],
                    );
                    json!({ "targetAccountId": link.user_id, "reason": reason }).to_string()
                }),
            }
        });
        Some(Self {
            description: format!(
                "{} {}",
                counting(
                    known.suggestions.len() as i64,
                    "mcm_xlink_count_one",
                    "mcm_xlink_count_other",
                ),
                counting(known.server_count, "mcm_xlink_on_one", "mcm_xlink_on_other",)
            ),
            suggestions: suggested.collect(),
        })
    }
}
