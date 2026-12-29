//! Interactions: the graph of who mentions, answers and reacts to whom, laid
//! out and drawn by `components/analytics/interaction_graph.js`, then the
//! reading of the conversations under it: the groups, the members that link
//! them, the closest pairs, and the active members nobody talks with.
mod bot_answers;
mod network;

use runique::prelude::*;

use bot_answers::{GraphAnswer, NetworkAnswer};
use dashboard_frame::people::shown_members::MemberFiles;
use guild_analytics::conversation;
use network::{Network, read, status, status_label};
use server_analytics_frame::overview::Ask;
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{text, text_with},
};

/// The members named at the top of the summary.
const TOP_CONNECTORS: usize = 5;

/// What `components/analytics/interactions.html` shows.
#[derive(Serialize)]
pub struct Interactions {
    /// `None` when it couldn't be read: the page offers to ask again.
    graph: Option<Graph>,
    retry: String,
    network: Option<Network>,
}

#[derive(Serialize)]
struct Graph {
    /// What the script lays out and draws.
    data: GraphData,
    members: String,
    links: String,
    /// Empty when every active member is drawn.
    hidden: String,
    connectors: Vec<Connector>,
}

#[derive(Serialize)]
struct GraphData {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

#[derive(Serialize)]
struct Node {
    id: String,
    label: String,
    avatar: Option<String>,
    activity: f64,
    /// `online`, `idle`, `dnd` or `offline`.
    status: &'static str,
    status_label: String,
    /// Their file, for who may see the members.
    file: Option<String>,
}

#[derive(Serialize)]
struct Edge {
    from: String,
    to: String,
    /// `mention`, `reply` or `reaction`.
    kind: String,
    count: f64,
}

#[derive(Serialize)]
struct Connector {
    id: String,
    rank: usize,
    label: String,
    initials: String,
    avatar: Option<String>,
    status: &'static str,
    actions: String,
}

/// The graph follows the period alone, the reading under it every filter.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Interactions {
    let settings = ask.settings;
    let graph_path = format!("/analytics/interactions?{}", settings.period_query());
    let network_path = format!("/analytics/conversation/network?{}", settings.query());
    let (graph, network) = tokio::join!(
        read_answer::<GraphAnswer>(async {
            conversation::interactions::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&graph_path)?,
            )
            .await
        }),
        read_answer::<NetworkAnswer>(async {
            conversation::network::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&network_path)?,
            )
            .await
        }),
    );
    Interactions {
        graph: graph.map(|answer| drawn(answer, members)),
        retry: settings.href("interactions", &[]),
        network: network.map(|answer| read(&answer, members)),
    }
}

fn drawn(answer: GraphAnswer, members: &MemberFiles<'_>) -> Graph {
    let nodes: Vec<Node> = answer
        .nodes
        .iter()
        .map(|node| {
            let shown = members.show(&node.id, None, node.avatar.as_deref());
            let status = status(node.status.as_deref());
            Node {
                id: shown.id,
                label: node
                    .label
                    .clone()
                    .filter(|label| !label.is_empty())
                    .unwrap_or_else(|| text("d6_gig_member_fallback")),
                avatar: shown.avatar_url,
                activity: node.activity_count,
                status,
                status_label: status_label(status),
                file: shown.file,
            }
        })
        .collect();
    let mut ranked: Vec<&Node> = nodes.iter().collect();
    ranked.sort_by(|a, b| b.activity.total_cmp(&a.activity));
    let connectors = ranked
        .iter()
        .take(TOP_CONNECTORS)
        .enumerate()
        .map(|(index, node)| Connector {
            id: node.id.clone(),
            rank: index + 1,
            label: node.label.clone(),
            initials: node
                .label
                .chars()
                .take(2)
                .collect::<String>()
                .to_uppercase(),
            avatar: node.avatar.clone(),
            status: node.status,
            actions: text_with(
                if node.activity > 1.0 {
                    "d6_gig_actions_count_other"
                } else {
                    "d6_gig_actions_count_one"
                },
                &[("count", &written_whole(node.activity))],
            ),
        })
        .collect();
    Graph {
        members: written_whole(nodes.len() as f64),
        links: written_whole(answer.edges.len() as f64),
        hidden: if answer.hidden_members_count > 0.0 {
            written_whole(answer.hidden_members_count)
        } else {
            String::new()
        },
        connectors,
        data: GraphData {
            nodes,
            edges: answer
                .edges
                .into_iter()
                .map(|edge| Edge {
                    from: edge.from,
                    to: edge.to,
                    kind: edge.kind,
                    count: edge.count,
                })
                .collect(),
        },
    }
}

/// The graph writes its counts bare, as Svelte did.
fn written_whole(value: f64) -> String {
    format!("{value:.0}")
}
