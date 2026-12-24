//! The tournament of an event.
use runique::prelude::{serde_json::Value, *};

/// `/events/{id}/tournament`.
#[derive(Deserialize)]
pub struct TournamentAnswer {
    pub tournament: Option<Tournament>,
}

#[derive(Deserialize)]
pub struct Tournament {
    pub event: TournamentEvent,
    #[serde(default)]
    pub registrations: i64,
    #[serde(default)]
    pub seeded: bool,
    pub settings: Settings,
    #[serde(default)]
    pub entrants: Vec<Entrant>,
    #[serde(default)]
    pub stages: Vec<Stage>,
    #[serde(default)]
    pub standings: Vec<Standing>,
    pub champion: Option<Entrant>,
}

#[derive(Deserialize)]
pub struct TournamentEvent {
    #[serde(default)]
    pub title: String,
    /// Shown on its public page.
    pub description: Option<String>,
    #[serde(default)]
    pub status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub best_of: i64,
    pub final_best_of: Option<i64>,
    #[serde(default)]
    pub set_detail: bool,
    #[serde(default)]
    pub team_size: i64,
    #[serde(default)]
    pub group_qualifiers: i64,
}

#[derive(Deserialize)]
pub struct Entrant {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub seed: i64,
    #[serde(default)]
    pub members: Vec<String>,
}

/// A group, or a tree of the tournament: `W`, `L`, `GF`, `P3`, `PO`, or `G0`
/// and the following for the groups.
#[derive(Deserialize)]
pub struct Stage {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub rounds: Vec<Vec<Match>>,
    #[serde(default)]
    pub table: Vec<GroupRow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub round: i64,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub number: i64,
    #[serde(default)]
    pub best_of: i64,
    pub player1: Option<Entrant>,
    pub player2: Option<Entrant>,
    #[serde(default)]
    pub score1: i64,
    #[serde(default)]
    pub score2: i64,
    /// The score of each set, when the tournament asks for it.
    #[serde(default)]
    pub sets: Value,
    pub winner: Option<i64>,
    #[serde(default)]
    pub status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub entrant: Entrant,
    #[serde(default)]
    pub rank: i64,
    #[serde(default)]
    pub wins: i64,
    #[serde(default)]
    pub losses: i64,
    #[serde(default)]
    pub sets_won: i64,
    #[serde(default)]
    pub sets_lost: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub entrant: Entrant,
    pub placement: Option<i64>,
    #[serde(default)]
    pub wins: i64,
    #[serde(default)]
    pub losses: i64,
    #[serde(default)]
    pub sets_won: i64,
    #[serde(default)]
    pub sets_lost: i64,
}

impl Match {
    /// Its two players are known: its score can be given.
    pub fn is_ready(&self) -> bool {
        let has_both = self.player1.is_some() && self.player2.is_some();
        has_both && !matches!(self.status.as_str(), "waiting" | "bye")
    }

    pub fn is_played(&self) -> bool {
        matches!(self.status.as_str(), "done" | "live")
    }
}
