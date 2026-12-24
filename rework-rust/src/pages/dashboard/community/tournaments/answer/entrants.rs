//! Who plays, and what changed since the start.
use runique::prelude::*;

use super::board::MatchKind;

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
