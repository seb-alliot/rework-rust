//! What each member of the staff handled over the period.
use runique::prelude::Serialize;
use runique::prelude::{serde_json::Value, *};

use super::{
    MOST_AGENTS,
    durations::{InOrder, average, durations, minutes_between},
    service_clock::Ticket,
};

/// What a member of the staff handled over the period.
#[derive(Default)]
struct Agent {
    name: Option<String>,
    handled: usize,
    closed: usize,
    unanswered: usize,
    first_responses: Vec<f64>,
    resolutions: Vec<f64>,
}

fn handled_by_agent(opened: &[&Ticket]) -> InOrder<Agent> {
    let mut agents: InOrder<Agent> = InOrder::new();
    for ticket in opened {
        if let Some(claimed_by) = ticket.claimed_by_id.as_deref() {
            let agent = agents.entry(claimed_by);
            if agent.name.is_none() {
                agent.name.clone_from(&ticket.claimed_by_name);
            }
            agent.handled += 1;
            agent.unanswered += usize::from(ticket.staff_reminders > 0);
            if let Some(closed_at) = ticket.closed_at {
                agent.closed += 1;
                agent
                    .resolutions
                    .push(minutes_between(ticket.created_at, closed_at));
            }
        }
        if let (Some(responder), Some(answered_at)) = (
            ticket.first_responder_id.as_deref(),
            ticket.first_response_at,
        ) {
            let agent = agents.entry(responder);
            if agent.name.is_none() && ticket.claimed_by_id.as_deref() == Some(responder) {
                agent.name.clone_from(&ticket.claimed_by_name);
            }
            agent
                .first_responses
                .push(minutes_between(ticket.created_at, answered_at));
        }
    }
    agents
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatistics {
    pub user_id: String,
    pub name: String,
    pub handled: usize,
    pub closed: usize,
    pub first_response: Value,
    pub resolution: Value,
    pub rating: Option<f64>,
    pub ratings: usize,
    pub open_now: usize,
    pub unanswered: usize,
}

/// Those who handled the most first. `ratings` are of the period, each with
/// the staff member it is for.
pub(super) fn agents_shown(
    opened: &[&Ticket],
    active: &[Ticket],
    ratings: &[(i32, Option<String>, NaiveDateTime)],
    since: NaiveDateTime,
) -> Vec<AgentStatistics> {
    let mut agents = handled_by_agent(opened);
    let mut notes_by_staff: HashMap<&str, Vec<f64>> = HashMap::new();
    for (note, staff_id, created_at) in ratings {
        if let Some(staff_id) = staff_id.as_deref().filter(|id| !id.is_empty())
            && *created_at >= since
        {
            notes_by_staff
                .entry(staff_id)
                .or_default()
                .push(f64::from(*note));
        }
    }
    let mut open_by_staff: HashMap<&str, usize> = HashMap::new();
    for claimed_by in active
        .iter()
        .filter_map(|ticket| ticket.claimed_by_id.as_deref())
    {
        *open_by_staff.entry(claimed_by).or_default() += 1;
    }
    agents.entries.sort_by(|(_, one), (_, other)| {
        other
            .handled
            .cmp(&one.handled)
            .then(other.first_responses.len().cmp(&one.first_responses.len()))
    });
    agents
        .entries
        .iter()
        .take(MOST_AGENTS)
        .map(|(user_id, agent)| {
            let own = notes_by_staff
                .get(user_id.as_str())
                .map_or(&[][..], Vec::as_slice);
            AgentStatistics {
                user_id: user_id.to_string(),
                name: agent
                    .name
                    .as_deref()
                    .unwrap_or(user_id.as_str())
                    .to_string(),
                handled: agent.handled,
                closed: agent.closed,
                first_response: durations(&agent.first_responses),
                resolution: durations(&agent.resolutions),
                rating: average(own),
                ratings: own.len(),
                open_now: open_by_staff.get(user_id.as_str()).copied().unwrap_or(0),
                unanswered: agent.unanswered,
            }
        })
        .collect()
}
