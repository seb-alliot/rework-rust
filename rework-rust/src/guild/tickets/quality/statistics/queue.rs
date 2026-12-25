//! The queue as it is now, and how the delays of the period kept the
//! objectives of the server.
use chrono::TimeDelta;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    durations::{durations, minutes_between, share_kept},
    service_clock::{ClockState, Objectives, Ticket, clock},
};
use base::common::writing::format::iso_date;
use entities_support::ticket::TicketStatus;

/// The delays of the tickets opened over the period.
#[derive(Default)]
pub(super) struct Delays {
    first_responses: Vec<f64>,
    resolutions: Vec<f64>,
    answers_measured: usize,
    answers_kept: usize,
    resolutions_measured: usize,
    resolutions_kept: usize,
}

impl Delays {
    pub(super) fn of(opened: &[&Ticket], objectives: &Objectives, now: NaiveDateTime) -> Self {
        let mut delays = Self::default();
        for ticket in opened {
            if let Some(answered_at) = ticket.first_response_at {
                delays
                    .first_responses
                    .push(minutes_between(ticket.created_at, answered_at));
            }
            if let Some(closed_at) = ticket.closed_at {
                delays
                    .resolutions
                    .push(minutes_between(ticket.created_at, closed_at));
            }
            let answer = clock(
                ticket,
                objectives.first_response,
                ticket.first_response_at,
                now,
            );
            if let Some(answer) = answer.filter(|clock| clock.is_measured()) {
                delays.answers_measured += 1;
                delays.answers_kept += usize::from(answer.state == ClockState::Met);
            }
            let resolution = clock(ticket, objectives.resolution, ticket.closed_at, now);
            if let Some(resolution) = resolution.filter(|clock| clock.is_measured()) {
                delays.resolutions_measured += 1;
                delays.resolutions_kept += usize::from(resolution.state == ClockState::Met);
            }
        }
        delays
    }

    pub(super) fn first_response(&self) -> Value {
        durations(&self.first_responses)
    }

    pub(super) fn resolution(&self) -> Value {
        durations(&self.resolutions)
    }

    /// The share of the objectives kept.
    pub(super) fn objectives_kept(&self, objectives: &Objectives) -> Value {
        let minutes_of = |delay: Option<TimeDelta>| delay.map(|delay| delay.num_minutes());
        json!({
            "configured": objectives.first_response.is_some() || objectives.resolution.is_some(),
            "firstResponseMinutes": minutes_of(objectives.first_response),
            "resolutionHours": objectives.resolution.map(|delay| delay.num_hours()),
            "firstResponseMet": share_kept(self.answers_kept, self.answers_measured),
            "resolutionMet": share_kept(self.resolutions_kept, self.resolutions_measured),
        })
    }
}

/// The tickets the staff is working on, and those that ask for an action.
pub(super) fn backlog(active: &[Ticket], objectives: &Objectives, now: NaiveDateTime) -> Value {
    // A first answer that came late counts in the share of objectives kept,
    // not here: only what asks for an action does.
    let mut breached = 0;
    for ticket in active {
        let answer = clock(
            ticket,
            objectives.first_response,
            ticket.first_response_at,
            now,
        );
        let resolution = clock(ticket, objectives.resolution, ticket.closed_at, now);
        let answer_is_late =
            answer.is_some_and(|clock| clock.state == ClockState::Breached && !clock.is_done);
        let resolution_is_late =
            resolution.is_some_and(|clock| clock.state == ClockState::Breached);
        breached += usize::from(answer_is_late || resolution_is_late);
    }
    let waiting_staff = active
        .iter()
        .filter(|ticket| ticket.waits_for_staff())
        .count();
    let unassigned = active
        .iter()
        .filter(|ticket| {
            ticket.status == Some(TicketStatus::Open) && ticket.claimed_by_id.is_none()
        })
        .count();
    let oldest = active.iter().map(|ticket| ticket.created_at).min();
    json!({
            "active": active.len(),
            "unassigned": unassigned,
            "waitingStaff": waiting_staff,
            "breached": breached,
            "oldestActiveAt": oldest.as_ref().map(iso_date),
    })
}
