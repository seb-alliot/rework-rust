//! The tournaments of the server, as the bot answers them. The bot works out the
//! whole board at each reading: nothing here is a rule of the game.
use runique::prelude::*;

/// `/tournaments`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub tournaments: Vec<Listed>,
    pub can_create_events: Option<bool>,
}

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

#[derive(Clone, Default, Deserialize)]
pub struct Entrant {
    pub id: String,
    pub name: String,
    pub seed: i64,
    /// Kept for who will qualify.
    #[serde(default)]
    pub placeholder: bool,
    #[serde(default)]
    pub withdrawn: bool,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MatchKind {
    Duel,
    Heat,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MatchStatus {
    Waiting,
    Ready,
    Done,
    Bye,
}

impl MatchStatus {
    pub fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Ready => "ready",
            Self::Done => "done",
            Self::Bye => "bye",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub phase: usize,
    pub stage: String,
    pub round: i64,
    pub position: i64,
    pub number: i64,
    pub kind: MatchKind,
    pub best_of: i64,
    pub slots: Vec<Option<Entrant>>,
    /// Sets won by each in a duel, the place of each in a lobby.
    pub scores: Option<Vec<i64>>,
    pub winner: Option<usize>,
    pub status: MatchStatus,
    #[serde(default)]
    pub forfeit: bool,
    pub schedule: Option<Schedule>,
}

impl Match {
    /// Sets to win.
    pub fn need(&self) -> i64 {
        self.best_of / 2 + 1
    }

    /// Where the bot takes its result: `results/{…}`.
    pub fn path(&self) -> String {
        let Self {
            phase,
            stage,
            round,
            position,
            ..
        } = self;
        format!("{phase}/{stage}/{round}/{position}")
    }

    /// The same in the address of the page.
    pub fn key(&self) -> String {
        self.path().replace('/', "-")
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub starts_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub place: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRow {
    pub entrant: Entrant,
    pub rank: i64,
    pub played: i64,
    pub wins: i64,
    pub losses: i64,
    pub sets_won: i64,
    pub sets_lost: i64,
    pub points: i64,
    /// The wins of the opponents met.
    pub buchholz: i64,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum StageKind {
    Bracket,
    Group,
    Swiss,
    Points,
    Heats,
}

#[derive(Deserialize)]
pub struct Stage {
    /// `W`, `L`, `GF`, `P3`, `G0`…, `S`, `P` or `H`.
    pub id: String,
    pub kind: StageKind,
    pub rounds: Vec<Vec<Match>>,
    pub table: Option<Vec<TableRow>>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LayoutState {
    Auto,
    Manual,
    /// The matches picked by hand no longer hold every player.
    Ignored,
}

#[derive(Deserialize)]
pub struct PhaseView {
    pub kind: PhaseKind,
    pub name: String,
    pub entrants: Vec<Entrant>,
    pub known: bool,
    pub complete: bool,
    pub layout: LayoutState,
    pub stages: Vec<Stage>,
    pub flow: Node,
}

impl PhaseView {
    pub fn matches(&self) -> impl Iterator<Item = &Match> {
        self.stages
            .iter()
            .flat_map(|stage| stage.rounds.iter().flatten())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub entrant: Entrant,
    /// `None` while they still play.
    pub placement: Option<i64>,
    pub wins: i64,
    pub losses: i64,
    pub sets_won: i64,
    pub sets_lost: i64,
    pub points: i64,
}

#[derive(Deserialize)]
pub struct Board {
    pub phases: Vec<PhaseView>,
    pub standings: Vec<Standing>,
    pub champion: Option<Entrant>,
    pub complete: bool,
}

impl Board {
    /// Those whose players are known, the scheduled ones first.
    pub fn agenda(&self) -> Vec<&Match> {
        let mut ready: Vec<_> = self
            .phases
            .iter()
            .flat_map(PhaseView::matches)
            .filter(|played| played.status == MatchStatus::Ready)
            .collect();
        ready.sort_by_key(|played| {
            let date = played
                .schedule
                .as_ref()
                .and_then(|schedule| schedule.starts_at);
            (
                date.map_or(i64::MAX, |date| date.timestamp()),
                played.number,
            )
        });
        ready
    }
}

/// A live draw: the names come out one by one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draw {
    pub starts_at: DateTime<Utc>,
    pub step_ms: i64,
    pub total: i64,
    pub revealed: i64,
}

/// `/tournaments/{id}`.
#[derive(Deserialize)]
pub struct Detail {
    pub tournament: Tournament,
    pub entrants: Vec<Registered>,
    #[serde(default)]
    pub waiters: Vec<Player>,
    pub board: Board,
    pub draw: Option<Draw>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registered {
    pub id: String,
    /// `None` for a free name.
    pub user_id: Option<String>,
    pub name: String,
    /// Zero for a name not drawn yet.
    pub seed: i64,
    pub avatar_url: Option<String>,
    pub withdrawn: bool,
    /// The players of a team, its captain first.
    #[serde(default)]
    pub members: Vec<Player>,
    /// What lets a player join the team.
    pub team_code: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub user_id: String,
    pub name: String,
}

/// `/tournaments/{id}/history`, the last entry first.
#[derive(Deserialize)]
pub struct History {
    pub changes: Vec<Change>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub id: String,
    pub match_number: i64,
    pub kind: MatchKind,
    pub entrant_ids: Vec<String>,
    /// Empty when the result was cleared.
    pub scores: Vec<i64>,
    pub previous_scores: Vec<i64>,
    /// `None` for a vote, empty for who left.
    pub changed_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub undone: bool,
}
