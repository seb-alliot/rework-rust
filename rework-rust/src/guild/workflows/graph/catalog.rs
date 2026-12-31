//! The nodes that exist, with their ports and settings. `nodes.json` is written from
//! `packages/shared/src/workflow/catalog.ts` by `scripts/workflow_from_shared.mjs`: run it
//! again whenever that file changes, never edit the result.
use runique::prelude::serde_json::{self, Value};
use runique::prelude::{HashMap, LazyLock};
use serde::Deserialize;

use base_writing::sent_values::cut_text;

/// A year: longer, it is no cooldown any more.
pub const LONGEST_COOLDOWN_SECONDS: i64 = 31_536_000;
/// Thirty days, the most the editor lets a node wait.
pub const LONGEST_DELAY_SECONDS: i64 = 2_592_000;
/// Ten years: no member gets there later.
pub const MOST_MEMBER_DAYS: i64 = 3650;
pub const LONGEST_VARIABLE_NAME: usize = 50;
/// So that the key of a button fits in its identifier on Discord.
pub const LONGEST_BUTTON_KEY: usize = 32;
/// The most coins one action gives or takes.
pub const MOST_COINS: i64 = 1_000_000;
pub const MOST_XP: i64 = 1_000_000;
/// A year.
pub const LONGEST_TEMPORARY_ROLE_MINUTES: i64 = 525_600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Trigger,
    Flow,
    Action,
    Data,
    Logic,
}

/// What goes through a port. `Exec` is the flow, all the others are data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum PortKind {
    Exec,
    Member,
    Role,
    Channel,
    Message,
    Guild,
    String,
    Number,
    Boolean,
    List,
}

impl PortKind {
    /// Whether what comes out of a port of this kind may go in one of kind `other`: any
    /// data can be written as text.
    pub fn connects_to(self, other: Self) -> bool {
        self == other || (other == Self::String && self != Self::Exec)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: PortKind,
    /// What a list holds.
    #[serde(default)]
    pub item_type: Option<PortKind>,
    /// Whether the node runs without anything in it.
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// What is set in the node itself.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub key: String,
    pub label: String,
    /// `text`, `number`, `select`, `channels`…
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub default_value: Value,
    #[serde(default)]
    pub options: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
pub struct NodeDef {
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    pub category: Category,
    /// What starts it, for a trigger.
    #[serde(default)]
    pub event: Option<String>,
    /// The module without which the node does nothing.
    #[serde(default)]
    pub module: Option<String>,
    /// Those every node of this kind has: `ports` gives the ones of a given node.
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    #[serde(default)]
    pub config: Vec<Setting>,
}

impl NodeDef {
    pub fn setting(&self, key: &str) -> Option<&Setting> {
        self.config.iter().find(|setting| setting.key == key)
    }
}

/// The words the triggers give for the keys of an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Family {
    BanAppealDecision,
    ChannelHealth,
    DropReward,
    FishRarity,
    FunGame,
    SanctionType,
    StarboardRemoval,
    SuggestionStatus,
    TaskPriority,
}

#[derive(Deserialize)]
struct Generated {
    nodes: Vec<NodeDef>,
    labels: HashMap<Family, HashMap<String, String>>,
}

struct Catalog {
    nodes: HashMap<String, NodeDef>,
    labels: HashMap<Family, HashMap<String, String>>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let Generated { nodes, labels } =
        serde_json::from_str(include_str!("nodes.json")).expect("the catalog can be read");
    let nodes = nodes.into_iter().map(|node| (node.kind.clone(), node));
    Catalog {
        nodes: nodes.collect(),
        labels,
    }
});

pub fn node(kind: &str) -> Option<&'static NodeDef> {
    CATALOG.nodes.get(kind)
}

/// `key` in French, as every value of an automation; itself when it has no word.
pub fn label_of(family: Family, key: &str) -> &str {
    let words = CATALOG.labels.get(&family);
    words
        .and_then(|words| words.get(key))
        .map_or(key, String::as_str)
}

/// What the days of a trigger are counted from: no event starts these, a task looks for the
/// members who got there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DaysSince {
    Joined,
    LastMessage,
}

impl DaysSince {
    pub fn of_trigger(kind: &str) -> Option<Self> {
        match kind {
            "OnMemberTenure" => Some(Self::Joined),
            "OnMemberInactive" => Some(Self::LastMessage),
            _ => None,
        }
    }
}

/// Whom a cooldown holds back, read from what the trigger gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CooldownScope {
    Member,
    Channel,
    Guild,
}

impl CooldownScope {
    /// The whole server for what isn't a scope.
    pub fn of(set: &Value) -> Self {
        match set.as_str() {
            Some("member") => Self::Member,
            Some("channel") => Self::Channel,
            _ => Self::Guild,
        }
    }

    /// The output of the trigger it reads, none for the whole server.
    pub fn output(self) -> Option<&'static str> {
        match self {
            Self::Member => Some("member"),
            Self::Channel => Some("channel"),
            Self::Guild => None,
        }
    }
}

/// The name of a variable as it is kept, empty when there is none.
pub fn variable_name(set: &Value) -> String {
    let name = set.as_str().unwrap_or_default().trim().to_lowercase();
    cut_text(&name, LONGEST_VARIABLE_NAME).to_string()
}
