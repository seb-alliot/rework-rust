//! What the rule of the tournaments answers.
use runique::prelude::*;

use page_tournaments::answer::{Board, Draw, Phase, Status};

/// `/api/public/guilds/{guild_id}/brackets/{tournament_id}`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) enabled: bool,
    pub(super) guild_name: Option<String>,
    pub(super) guild_icon: Option<String>,
    pub(super) tournament: Option<Tournament>,
    #[serde(default)]
    pub(super) entrants: Vec<Entrant>,
    pub(super) board: Option<Board>,
    pub(super) draw: Option<Draw>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tournament {
    pub(super) id: String,
    pub(super) title: String,
    #[serde(default)]
    pub(super) description: String,
    pub(super) status: Status,
    pub(super) phases: Vec<Phase>,
    /// Players in a team; 1 when each plays alone.
    pub(super) team_size: i64,
    /// A tournament cancelled on its way keeps its board; opening it again clears
    /// this.
    pub(super) started_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Entrant {
    pub(super) id: String,
    pub(super) name: String,
    /// Zero for a name not drawn yet.
    pub(super) seed: i64,
    pub(super) avatar_url: Option<String>,
    pub(super) withdrawn: bool,
    /// The names of the players of a team, its captain first.
    pub(super) members: Vec<String>,
}
