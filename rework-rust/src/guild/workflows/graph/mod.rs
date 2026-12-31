//! The graph of an automation, as its editor writes it: nodes, and the wires between their
//! ports. `packages/shared/src/workflow/types.ts` is its other side.
pub mod catalog;
pub mod filters;
pub mod ports;

use runique::prelude::serde_json::{Map, Value};
use serde::{Deserialize, Deserializer};

use catalog::Category;

/// The most nodes a graph may be saved with.
pub const MOST_NODES: usize = 120;
/// The most nodes one run goes through.
pub const MOST_VISITS: i32 = 200;
/// The most turns of one run, all loops together.
pub const MOST_TURNS: i32 = 500;
/// How long one run may last, its waits aside.
pub const LONGEST_RUN_MS: i64 = 15_000;
/// How many loops may hold one another.
pub const DEEPEST_LOOPS: usize = 4;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Node {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, deserialize_with = "or_empty")]
    pub config: Map<String, Value>,
}

/// A wire, from the port of a node to the port of another.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    #[serde(default)]
    pub id: String,
    pub source: String,
    #[serde(default)]
    pub source_handle: String,
    pub target: String,
    #[serde(default)]
    pub target_handle: String,
}

fn or_empty<'de, D: Deserializer<'de>>(sent: D) -> Result<Map<String, Value>, D::Error> {
    Option::deserialize(sent).map(Option::unwrap_or_default)
}

impl Graph {
    /// The graph kept in `written`, `None` when it isn't one.
    pub fn of(written: &Value) -> Option<Self> {
        Self::deserialize(written).ok()
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// What starts the automation: the first trigger, there should be one.
    pub fn trigger(&self) -> Option<&Node> {
        self.nodes.iter().find(|node| {
            catalog::node(&node.kind).is_some_and(|known| known.category == Category::Trigger)
        })
    }

    /// The node the flow goes to, out of the port `handle` of the node `id`.
    pub fn target_of(&self, id: &str, handle: &str) -> Option<&str> {
        let mut edges = self.edges.iter();
        let wire = edges.find(|edge| edge.source == id && edge.source_handle == handle);
        wire.map(|edge| edge.target.as_str())
    }

    /// The wire that comes in the port `port` of the node `id`.
    pub fn edge_into(&self, id: &str, port: &str) -> Option<&Edge> {
        let mut edges = self.edges.iter();
        edges.find(|edge| edge.target == id && edge.target_handle == port)
    }
}

impl Node {
    /// The setting `key`, null when it was never set.
    pub fn setting(&self, key: &str) -> &Value {
        self.config.get(key).unwrap_or(&Value::Null)
    }
}
