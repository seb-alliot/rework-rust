//! Where a run is, kept in `workflow_executions.context` while it waits. The names are those
//! of `ExecutionState` in `apps/bot/src/services/features/workflow/engine.ts`: a run one bot
//! left waiting may go on with the other. What is added is optional.
use runique::prelude::serde_json::{Map, Value};
use runique::prelude::{HashMap, NaiveDateTime};
use serde::{Deserialize, Serialize};

/// Among what the trigger gave, how many times it already ran for this member: kept with
/// the run, it is read again after a wait as it was at the start.
pub const RUN_INFO: &str = "__run";

/// What is left to do, the last one first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Frame {
    /// A node to run.
    Node { node_id: String },
    /// A loop to go on with.
    Loop {
        node_id: String,
        items: Vec<Value>,
        index: usize,
    },
}

/// Where a loop is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    #[serde(default)]
    pub item: Value,
    pub index: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub stack: Vec<Frame>,
    pub trigger_outputs: Map<String, Value>,
    /// By node.
    #[serde(default)]
    pub loop_values: HashMap<String, Turn>,
    /// What each action gave the last time it ran, by node: unlike the values read on
    /// demand, it outlives the turns of a loop and the waits.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub action_outputs: HashMap<String, Map<String, Value>>,
    #[serde(default)]
    pub node_visits: i32,
    #[serde(default)]
    pub iterations: i32,
    /// The rank of the next step told: those after a wait come after those before it.
    #[serde(default)]
    pub step_order: i32,
    /// How many automations had already followed one another when it started. Without it, a
    /// chain cut by a wait would start from zero, and nothing would ever stop it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cascade_depth: Option<u32>,
    /// The server where it started, which isn't the one the run is kept under in a network.
    /// Not named `guildId`: the TypeScript bot would replace it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_server: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepStatus {
    #[serde(rename = "OK")]
    Done,
    #[serde(rename = "ERROR")]
    Failed,
    #[serde(rename = "SKIPPED")]
    Skipped,
}

impl StepStatus {
    /// As `workflow_execution_steps` keeps it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "OK",
            Self::Failed => "ERROR",
            Self::Skipped => "SKIPPED",
        }
    }
}

/// What happened at one node, which the dashboard shows again wire by wire.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub order: i32,
    pub node_id: String,
    pub node_type: String,
    pub status: StepStatus,
    pub inputs: Map<String, Value>,
    pub outputs: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub duration_ms: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Completed,
    /// For this reason, in French as the TypeScript bot writes it.
    Failed(String),
    /// Goes on then, from its state.
    Suspended {
        resume_at: NaiveDateTime,
    },
}
