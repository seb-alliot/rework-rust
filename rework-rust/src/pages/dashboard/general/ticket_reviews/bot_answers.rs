//! What the bot answers about the reviews.
use runique::prelude::*;

use super::asked::Period;

/// `/satisfaction`, since the first ticket.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Overall {
    pub(super) global: Totals,
    pub(super) by_staff: Vec<StaffTotals>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Totals {
    pub(super) average_rating: f64,
    pub(super) total_responses: i64,
    pub(super) distribution: Vec<Share>,
}

#[derive(Deserialize)]
pub(super) struct Share {
    pub(super) rating: i64,
    pub(super) count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StaffTotals {
    pub(super) staff_id: String,
    pub(super) staff: Option<Person>,
    pub(super) average_rating: f64,
    pub(super) total_responses: i64,
    pub(super) comment_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Person {
    pub(super) username: Option<String>,
    pub(super) display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
}

/// `/satisfaction/trend`: the period, and the one before.
#[derive(Deserialize)]
pub(super) struct Trend {
    pub(super) current: Vec<Day>,
    pub(super) previous: Vec<Day>,
    pub(super) summary: Summary,
}

#[derive(Deserialize)]
pub(super) struct Day {
    pub(super) date: String,
    #[serde(flatten)]
    pub(super) period: Period,
}

#[derive(Deserialize)]
pub(super) struct Summary {
    pub(super) current: Period,
    pub(super) previous: Period,
}

/// `/satisfaction/reviews`, a page of it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Found {
    pub(super) reviews: Vec<Review>,
    pub(super) total: i64,
    pub(super) has_more: bool,
}

/// Without its author when the server hides them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Review {
    pub(super) id: String,
    pub(super) rating: i64,
    pub(super) comment: Option<String>,
    pub(super) created_at: DateTime<Utc>,
    pub(super) ticket_id: String,
    pub(super) user_id: Option<String>,
    pub(super) user: Option<Person>,
    pub(super) staff_id: Option<String>,
    pub(super) staff: Option<Person>,
}
