//! A tournament and its phases.
use runique::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    #[serde(flatten)]
    pub tournament: Tournament,
    pub entrant_count: i64,
    /// While it runs.
    pub progress: Option<Progress>,
    /// Once it is over.
    pub champion: Option<String>,
    /// Members interested in its Discord event.
    pub interested: Option<i64>,
}

#[derive(Deserialize)]
pub struct Progress {
    pub played: i64,
    pub total: i64,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Draft,
    Registration,
    Running,
    Finished,
    Cancelled,
}

impl Status {
    /// The entrants still come and go.
    pub fn is_open(self) -> bool {
        matches!(self, Self::Draft | Self::Registration)
    }

    pub fn has_started(self) -> bool {
        matches!(self, Self::Running | Self::Finished)
    }

    pub fn is_over(self) -> bool {
        matches!(self, Self::Finished | Self::Cancelled)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tournament {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub channel_id: Option<String>,
    pub message_id: Option<String>,
    pub status: Status,
    pub phases: Vec<Phase>,
    /// None when it is zero.
    pub max_entrants: i64,
    #[serde(default)]
    pub required_role_ids: Vec<String>,
    /// Who enters the results from Discord.
    #[serde(default)]
    pub result_role_ids: Vec<String>,
    /// How long members vote for each match; zero when the staff enters the results.
    pub vote_minutes: i64,
    pub votes_at_once: i64,
    /// Players in a team; 1 when each plays alone.
    pub team_size: i64,
    pub scheduled_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PhaseKind {
    #[default]
    Single,
    Double,
    Groups,
    Swiss,
    Points,
    Heats,
}

impl PhaseKind {
    pub const ALL: [Self; 6] = [
        Self::Single,
        Self::Double,
        Self::Groups,
        Self::Swiss,
        Self::Points,
        Self::Heats,
    ];

    /// As the bot writes it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Single => "SINGLE",
            Self::Double => "DOUBLE",
            Self::Groups => "GROUPS",
            Self::Swiss => "SWISS",
            Self::Points => "POINTS",
            Self::Heats => "HEATS",
        }
    }

    /// Several players in the same game.
    pub fn has_lobbies(self) -> bool {
        matches!(self, Self::Points | Self::Heats)
    }

    pub fn is_bracket(self) -> bool {
        matches!(self, Self::Single | Self::Double)
    }

    /// The matches of its first round, picked by hand, are pairs.
    pub fn has_pairs(self) -> bool {
        self.is_bracket() || self == Self::Swiss
    }
}

/// The players of each match of the first round, or of each group; `None` is an
/// empty place.
pub type Layout = Vec<Vec<Option<String>>>;

/// Every setting of every kind of phase: the bot reads those of its kind, the
/// studio keeps the others while the member goes from one kind to another.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Phase {
    pub kind: PhaseKind,
    pub name: String,
    pub best_of: i64,
    /// As the others when `None`.
    pub final_best_of: Option<i64>,
    pub source: Source,
    pub third_place: bool,
    pub grand_final_reset: bool,
    pub group_count: i64,
    pub legs: i64,
    pub rounds: i64,
    pub lobby_size: i64,
    pub keep: i64,
    pub games: i64,
    pub points: Vec<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
}

/// Where the players of a phase come from: places of a phase before it, or of
/// the entrants.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Source {
    pub phase: Option<usize>,
    pub first: i64,
    pub last: i64,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
pub struct Places {
    pub first: i64,
    pub last: i64,
}

/// What becomes of the players of a phase, or of the entrants.
#[derive(Clone, Default, Deserialize)]
pub struct Node {
    pub plays: i64,
    /// Final places already taken before it.
    pub base: i64,
    pub routes: Vec<Route>,
    /// Final places of those who stop there.
    pub stops: Vec<Places>,
}

#[derive(Clone, Deserialize)]
pub struct Route {
    pub to: usize,
    #[serde(flatten)]
    pub places: Places,
}
