//! Interactions: the graph of who mentions, answers and reacts to whom, laid
//! out and drawn by `components/analytics/interaction_graph.js`, then the
//! reading of the conversations under it: the groups, the members that link
//! them, the closest pairs, and the active members nobody talks with.
use runique::prelude::*;

use super::{chart_card::written_number, overview::Ask};
use crate::pages::dashboard::shared::{
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{percent, text, text_with},
};

/// The members named at the top of the summary.
const TOP_CONNECTORS: usize = 5;

/// What the bot answers to `/analytics/interactions`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct GraphAnswer {
    nodes: Vec<NodeAnswer>,
    edges: Vec<EdgeAnswer>,
    hidden_members_count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct NodeAnswer {
    id: String,
    label: Option<String>,
    avatar: Option<String>,
    activity_count: f64,
    status: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct EdgeAnswer {
    from: String,
    to: String,
    #[serde(rename = "type")]
    kind: String,
    count: f64,
}

/// What the bot answers to `/analytics/conversation/network`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct NetworkAnswer {
    totals: Totals,
    groups: Vec<GroupAnswer>,
    bridges: Vec<BridgeAnswer>,
    pairs: Vec<PairAnswer>,
    isolated: Vec<IsolatedAnswer>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    members: f64,
    links: f64,
    reciprocity: Option<f64>,
    isolated_count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Named {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct GroupAnswer {
    size: f64,
    leaders: Vec<Named>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct BridgeAnswer {
    #[serde(flatten)]
    member: Named,
    groups: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PairAnswer {
    a: Named,
    b: Named,
    replies: f64,
    mentions: f64,
    reciprocal: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct IsolatedAnswer {
    #[serde(flatten)]
    member: Named,
    messages: f64,
}

/// What `components/analytics/interactions.html` shows.
#[derive(Serialize)]
pub struct Interactions {
    /// `None` when the bot didn't answer: the page offers to ask again.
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

#[derive(Serialize)]
struct Network {
    /// No link measured yet.
    is_empty: bool,
    tiles: Vec<Tile>,
    groups: Vec<Group>,
    bridges: Vec<Line>,
    pairs: Vec<Pair>,
    isolated: Vec<Line>,
}

#[derive(Serialize)]
struct Tile {
    label: String,
    value: String,
    hint: String,
}

#[derive(Serialize)]
struct Group {
    title: String,
    leaders: Vec<ShownMember>,
}

#[derive(Serialize)]
struct Line {
    member: ShownMember,
    meta: String,
}

#[derive(Serialize)]
struct Pair {
    a: ShownMember,
    b: ShownMember,
    reciprocal: bool,
    direction: String,
    counts: String,
}

/// The graph follows the period alone, the reading under it every filter.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Interactions {
    let settings = ask.settings;
    let graph_path = format!("/analytics/interactions?{}", settings.period_query());
    let network_path = format!("/analytics/conversation/network?{}", settings.query());
    let (graph, network) = tokio::join!(
        ask.visit.ask_bot::<GraphAnswer>(&graph_path),
        ask.visit.ask_bot::<NetworkAnswer>(&network_path),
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

fn status(status: Option<&str>) -> &'static str {
    match status {
        Some("online") => "online",
        Some("idle") => "idle",
        Some("dnd") => "dnd",
        _ => "offline",
    }
}

fn status_label(status: &str) -> String {
    match status {
        "online" => text("mcm_presence_online"),
        "idle" => text("d6_gig_status_idle"),
        "dnd" => text("mcm_presence_dnd"),
        _ => text("mcm_presence_offline"),
    }
}

fn read(answer: &NetworkAnswer, members: &MemberFiles<'_>) -> Network {
    let totals = &answer.totals;
    let show = |member: &Named| {
        members.show(
            &member.user_id,
            Some(
                member
                    .name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&text("an_member_fallback")),
            ),
            member.avatar_url.as_deref(),
        )
    };
    let tile = |label: &str, value: String, hint: Option<&str>| Tile {
        label: text(label),
        value,
        hint: hint.map(text).unwrap_or_default(),
    };
    Network {
        is_empty: totals.links == 0.0,
        tiles: vec![
            tile(
                "anx_net_members",
                written_number(totals.members),
                Some("anx_net_members_hint"),
            ),
            tile("anx_net_links", written_number(totals.links), None),
            tile(
                "anx_net_reciprocity",
                totals
                    .reciprocity
                    .map_or_else(|| "–".to_string(), |share| percent(share, 1)),
                Some("anx_net_reciprocity_hint"),
            ),
            tile(
                "anx_net_isolated",
                written_number(totals.isolated_count),
                Some("anx_net_isolated_hint"),
            ),
        ],
        groups: answer
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| Group {
                title: format!(
                    "{} · {}",
                    text_with("anx_net_group_n", &[("n", &(index + 1).to_string())]),
                    text_with(
                        "anx_net_group_size",
                        &[("count", &written_number(group.size))]
                    ),
                ),
                leaders: group.leaders.iter().map(show).collect(),
            })
            .collect(),
        bridges: answer
            .bridges
            .iter()
            .map(|bridge| Line {
                member: show(&bridge.member),
                meta: text_with(
                    "anx_net_bridge_groups",
                    &[("count", &written_number(bridge.groups))],
                ),
            })
            .collect(),
        pairs: answer
            .pairs
            .iter()
            .map(|pair| Pair {
                a: show(&pair.a),
                b: show(&pair.b),
                reciprocal: pair.reciprocal,
                direction: text(if pair.reciprocal {
                    "anx_net_mutual"
                } else {
                    "anx_net_one_way"
                }),
                counts: text_with(
                    "anx_net_pair_counts",
                    &[
                        ("replies", &written_number(pair.replies)),
                        ("mentions", &written_number(pair.mentions)),
                    ],
                ),
            })
            .collect(),
        isolated: answer
            .isolated
            .iter()
            .map(|member| Line {
                member: show(&member.member),
                meta: text_with(
                    "anx_net_messages",
                    &[("count", &written_number(member.messages))],
                ),
            })
            .collect(),
    }
}
