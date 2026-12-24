//! What the bot answers about the figures of a member of the staff.
use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    #[serde(default)]
    pub total_messages: f64,
    #[serde(default)]
    pub total_voice_minutes: f64,
    #[serde(default)]
    pub sanctions_issued: f64,
    #[serde(default)]
    pub active_warnings: f64,
}

/// The blocks the reader's role opens.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Visibility {
    #[serde(default)]
    pub discipline: bool,
    #[serde(default)]
    pub absences: bool,
    #[serde(default)]
    pub manager_notes: bool,
    #[serde(default)]
    pub api_keys: bool,
}

/// `GET /staff/members/{id}/scorecard`.
#[derive(Deserialize)]
pub struct ScorecardAnswer {
    pub scorecard: Option<Scorecard>,
}

/// A week of the staff member's work, against the week before.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scorecard {
    #[serde(default)]
    pub burnout_risk: bool,
    #[serde(default)]
    pub activity_drop_percent: f64,
    pub scores: Scores,
    #[serde(default)]
    pub message_count: f64,
    #[serde(default)]
    pub previous_message_count: f64,
    #[serde(default)]
    pub voice_minutes: f64,
    #[serde(default)]
    pub previous_voice_minutes: f64,
    #[serde(default)]
    pub sanctions_count: f64,
    #[serde(default)]
    pub previous_sanctions_count: f64,
    #[serde(default)]
    pub tickets_closed: f64,
    #[serde(default)]
    pub previous_tickets_closed: f64,
    #[serde(default)]
    pub meetings_attended: f64,
    #[serde(default)]
    pub previous_meetings_attended: f64,
}

/// Out of 100 each.
#[derive(Deserialize)]
pub struct Scores {
    #[serde(default)]
    pub overall: f64,
    #[serde(default)]
    pub messages: f64,
    #[serde(default)]
    pub voice: f64,
    #[serde(default)]
    pub moderation: f64,
    #[serde(default)]
    pub support: f64,
}
