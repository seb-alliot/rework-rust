//! How long a ticket waited, against the objectives.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use entities_support::ticket::TicketStatus;

/// The share of the delay left under which a ticket is at risk.
const AT_RISK_SHARE: f64 = 0.25;

/// What the statistics read of a ticket.
#[derive(Default)]
pub(crate) struct Ticket {
    pub status: Option<TicketStatus>,
    pub created_at: NaiveDateTime,
    pub(crate) first_response_at: Option<NaiveDateTime>,
    pub(crate) first_responder_id: Option<String>,
    pub(crate) closed_at: Option<NaiveDateTime>,
    pub(crate) claimed_by_id: Option<String>,
    pub(crate) claimed_by_name: Option<String>,
    pub(crate) type_label: Option<String>,
    pub(crate) tags: Vec<String>,
    pub last_member_message_at: Option<NaiveDateTime>,
    pub last_staff_message_at: Option<NaiveDateTime>,
    pub(crate) staff_reminders: i32,
}

impl Ticket {
    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            Some(TicketStatus::Open | TicketStatus::Claimed)
        )
    }

    /// Whether the staff owes the next message.
    pub fn waits_for_staff(&self) -> bool {
        self.is_active()
            && match (self.last_member_message_at, self.last_staff_message_at) {
                (_, None) => true,
                (Some(member), Some(staff)) => member > staff,
                (None, Some(_)) => false,
            }
    }
}

/// The delays the server promised, `None` for one it didn't set.
pub(crate) struct Objectives {
    pub first_response: Option<TimeDelta>,
    pub resolution: Option<TimeDelta>,
}

impl Objectives {
    /// From the settings of the server, where zero is none too.
    pub fn of(minutes: Option<i32>, hours: Option<i32>) -> Self {
        Self {
            first_response: minutes
                .filter(|minutes| *minutes != 0)
                .map(|minutes| TimeDelta::minutes(i64::from(minutes))),
            resolution: hours
                .filter(|hours| *hours != 0)
                .map(|hours| TimeDelta::hours(i64::from(hours))),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ClockState {
    Met,
    Breached,
    AtRisk,
    Running,
}

/// Where a ticket stands against one objective.
#[derive(Clone, Copy)]
pub(crate) struct Clock {
    pub state: ClockState,
    /// When the delay runs out.
    pub due: NaiveDateTime,
    pub(super) is_done: bool,
}

impl Clock {
    /// Whether the objective is settled: kept or missed, no longer running.
    pub(super) fn is_measured(self) -> bool {
        matches!(self.state, ClockState::Met | ClockState::Breached)
    }
}

/// `None` for a ticket closed before the delay ran out: nothing to measure.
pub(crate) fn clock(
    ticket: &Ticket,
    budget: Option<TimeDelta>,
    done_at: Option<NaiveDateTime>,
    now: NaiveDateTime,
) -> Option<Clock> {
    // A request waiting for approval, or for a place on the server, hasn't
    // started to count: the staff has nowhere to answer.
    let waits = matches!(
        ticket.status,
        Some(TicketStatus::Pending | TicketStatus::Queued | TicketStatus::Rejected)
    );
    let budget = budget.filter(|_| !waits)?;
    let due = ticket.created_at + budget;
    if let Some(done_at) = done_at {
        let state = if done_at <= due {
            ClockState::Met
        } else {
            ClockState::Breached
        };
        return Some(Clock {
            state,
            due,
            is_done: true,
        });
    }
    if !ticket.is_active() {
        return None;
    }
    let left = (due - now).num_milliseconds() as f64;
    let state = if left < 0.0 {
        ClockState::Breached
    } else if left < budget.num_milliseconds() as f64 * AT_RISK_SHARE {
        ClockState::AtRisk
    } else {
        ClockState::Running
    };
    Some(Clock {
        state,
        due,
        is_done: false,
    })
}
