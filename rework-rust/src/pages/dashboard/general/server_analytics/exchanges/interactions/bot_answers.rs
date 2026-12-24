//! What the bot answers about who speaks to whom.
use runique::prelude::*;

/// What the bot answers to `/analytics/interactions`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct GraphAnswer {
    pub(super) nodes: Vec<NodeAnswer>,
    pub(super) edges: Vec<EdgeAnswer>,
    pub(super) hidden_members_count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct NodeAnswer {
    pub(super) id: String,
    pub(super) label: Option<String>,
    pub(super) avatar: Option<String>,
    pub(super) activity_count: f64,
    pub(super) status: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct EdgeAnswer {
    pub(super) from: String,
    pub(super) to: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) count: f64,
}

/// What the bot answers to `/analytics/conversation/network`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct NetworkAnswer {
    pub(super) totals: Totals,
    pub(super) groups: Vec<GroupAnswer>,
    pub(super) bridges: Vec<BridgeAnswer>,
    pub(super) pairs: Vec<PairAnswer>,
    pub(super) isolated: Vec<IsolatedAnswer>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Totals {
    pub(super) members: f64,
    pub(super) links: f64,
    pub(super) reciprocity: Option<f64>,
    pub(super) isolated_count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Named {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) avatar_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct GroupAnswer {
    pub(super) size: f64,
    pub(super) leaders: Vec<Named>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct BridgeAnswer {
    #[serde(flatten)]
    pub(super) member: Named,
    pub(super) groups: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct PairAnswer {
    pub(super) a: Named,
    pub(super) b: Named,
    pub(super) replies: f64,
    pub(super) mentions: f64,
    pub(super) reciprocal: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct IsolatedAnswer {
    #[serde(flatten)]
    pub(super) member: Named,
    pub(super) messages: f64,
}
