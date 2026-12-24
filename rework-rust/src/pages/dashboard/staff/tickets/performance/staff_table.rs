//! What each member of the staff did over the period.
use runique::prelude::*;

use super::{LOW_RATING, Links, bot_answers::Agent, in_minutes, queue_and_subjects::SHORTEST_BAR};
use pages_core::dashboard::shared::{
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{decimal, number},
};

#[derive(Serialize)]
pub(super) struct AgentRow {
    pub(super) member: ShownMember,
    /// Against the one who handled the most, out of 100.
    bar: f64,
    handled: String,
    pub(super) closed: String,
    pub(super) first_response: String,
    pub(super) resolution: String,
    rating: String,
    ratings: Option<String>,
    is_rating_low: bool,
    open_now: String,
    pub(super) unanswered: String,
    has_unanswered: bool,
}

impl Links<'_> {
    pub(super) fn agents(&self, agents: &[Agent], files: &MemberFiles) -> Vec<AgentRow> {
        let sort = Sort::called(&self.asked.sort);
        let mut agents: Vec<&Agent> = agents.iter().collect();
        agents.sort_by(|a, b| (sort.value)(b).total_cmp(&(sort.value)(a)));
        let most = agents.iter().map(|agent| agent.handled).max();
        let most = most.unwrap_or_default().max(1) as f64;
        agents
            .into_iter()
            .map(|agent| AgentRow {
                member: files.show(&agent.user_id, Some(&agent.name), None),
                bar: (agent.handled as f64 / most * 100.0).max(SHORTEST_BAR),
                handled: number(agent.handled),
                closed: number(agent.closed),
                first_response: in_minutes(agent.first_response.median),
                resolution: in_minutes(agent.resolution.median),
                rating: rating(agent.rating),
                ratings: (agent.ratings > 0).then(|| number(agent.ratings)),
                is_rating_low: agent.rating.is_some_and(|rating| rating < LOW_RATING),
                open_now: number(agent.open_now),
                unanswered: number(agent.unanswered),
                has_unanswered: agent.unanswered > 0,
            })
            .collect()
    }
}

/// `4,3/5`, `—` without one.
pub(super) fn rating(rating: Option<f64>) -> String {
    rating.map_or_else(
        || "—".to_string(),
        |rating| format!("{}/5", decimal(rating, 1)),
    )
}

/// How the staff is ordered, the most first.
pub(super) struct Sort {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    value: fn(&Agent) -> f64,
}

impl Sort {
    pub(super) const ALL: [Self; 7] = [
        Self {
            id: "handled",
            label: "th_col_handled",
            value: |agent| agent.handled as f64,
        },
        Self {
            id: "closed",
            label: "th_col_closed",
            value: |agent| agent.closed as f64,
        },
        Self {
            id: "firstResponse",
            label: "th_col_first_response",
            value: |agent| -agent.first_response.median.unwrap_or(f64::INFINITY),
        },
        Self {
            id: "resolution",
            label: "th_col_resolution",
            value: |agent| -agent.resolution.median.unwrap_or(f64::INFINITY),
        },
        Self {
            id: "rating",
            label: "th_col_csat",
            value: |agent| agent.rating.unwrap_or(-1.0),
        },
        Self {
            id: "openNow",
            label: "th_col_open",
            value: |agent| agent.open_now as f64,
        },
        Self {
            id: "unanswered",
            label: "th_col_unanswered",
            value: |agent| agent.unanswered as f64,
        },
    ];

    /// The one called `id`, else by tickets handled.
    pub(super) fn called(id: &str) -> &'static Self {
        const SORTS: &[Sort] = &Sort::ALL;
        SORTS.iter().find(|sort| sort.id == id).unwrap_or(&SORTS[0])
    }
}
