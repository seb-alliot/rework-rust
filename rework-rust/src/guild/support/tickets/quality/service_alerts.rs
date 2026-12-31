//! When the staff is called on for a ticket: a member left without an answer, an objective
//! about to be missed, or missed.
// Bot: ticketHelpdesk.ts, `staffReminderDue`, `slaAlertDue`, `raisePriority`.
use runique::{chrono::TimeDelta, prelude::*};

use super::statistics::{Clock, ClockState, Objectives, Ticket, clock};
use crate::setup::settings::TicketSettings;
use entities_support::ticket::Model;

/// An older miss is no longer told: turning the alerts on doesn't wake up all the past.
const TOLD_FOR: TimeDelta = TimeDelta::hours(24);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Objective {
    FirstResponse,
    Resolution,
}

#[derive(Clone, Copy)]
pub struct Alert {
    pub objective: Objective,
    /// Missed, or only about to be.
    pub is_missed: bool,
}

fn measured(ticket: &Model) -> Ticket {
    Ticket {
        status: Some(ticket.status.clone()),
        created_at: ticket.created_at,
        last_member_message_at: ticket.last_member_message_at,
        last_staff_message_at: ticket.last_staff_message_at,
        ..Ticket::default()
    }
}

/// Since when the member waits for the staff, once it has lasted `minutes` and nobody was
/// reminded of it: each wait is told once.
pub fn waits_since(ticket: &Model, minutes: i32, now: NaiveDateTime) -> Option<NaiveDateTime> {
    if !measured(ticket).waits_for_staff() {
        return None;
    }
    let since = match ticket.last_staff_message_at {
        Some(_) => ticket.last_member_message_at?,
        None => ticket.created_at,
    };
    let reminded_at = ticket.staff_reminder_sent_at;
    let is_told = reminded_at.is_some_and(|reminded_at| reminded_at >= since);
    let has_lasted = now - since >= TimeDelta::minutes(i64::from(minutes));
    (has_lasted && !is_told).then_some(since)
}

/// What to tell of the objectives now. Each stage is told once by ticket, and an objective
/// already met, even late, no longer counts.
pub fn alert_due(ticket: &Model, settings: &TicketSettings, now: NaiveDateTime) -> Option<Alert> {
    if ticket.sla_breached_at.is_some() {
        return None;
    }
    let objectives = Objectives::of(
        settings.ticket_sla_first_response_minutes,
        settings.ticket_sla_resolution_hours,
    );
    let measured = measured(ticket);
    let running = |budget, done_at: Option<NaiveDateTime>| -> Option<Clock> {
        match done_at {
            Some(_) => None,
            None => clock(&measured, budget, None, now),
        }
    };
    let clocks = [
        (
            Objective::FirstResponse,
            running(objectives.first_response, ticket.first_response_at),
        ),
        (
            Objective::Resolution,
            running(objectives.resolution, ticket.closed_at),
        ),
    ];
    let first = |is_it: &dyn Fn(Clock) -> bool| {
        let mut clocks = clocks.iter();
        let found = clocks.find(|(_, clock)| clock.is_some_and(is_it));
        found.map(|(objective, _)| *objective)
    };
    let is_just_missed =
        |clock: Clock| clock.state == ClockState::Breached && now - clock.due <= TOLD_FOR;
    if let Some(objective) = first(&is_just_missed) {
        return Some(Alert {
            objective,
            is_missed: true,
        });
    }
    if ticket.sla_warned_at.is_some() {
        return None;
    }
    let objective = first(&|clock| clock.state == ClockState::AtRisk)?;
    Some(Alert {
        objective,
        is_missed: false,
    })
}

/// The priority above `priority`; an unknown one counts as the usual one.
pub fn raised(priority: &str) -> &'static str {
    match priority {
        "LOW" => "NORMAL",
        "HIGH" | "URGENT" => "URGENT",
        _ => "HIGH",
    }
}
