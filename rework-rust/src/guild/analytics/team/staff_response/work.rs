//! What each member of the staff did, and the hours when the tickets wait.
use runique::chrono::Datelike;
use runique::chrono_tz::Tz;
use runique::prelude::HashMap;

use super::{ListedStaffMember, Ticket};
use crate::{activity::activity_heatmap::slot_of, median, share};

/// What one member of the staff did.
#[derive(Default)]
pub(super) struct Work<'a> {
    /// The name kept on the ticket they were first met on.
    kept_name: Option<&'a str>,
    pub(super) claimed: i64,
    closed: i64,
    waits: Vec<f64>,
}

impl Work<'_> {
    pub(super) fn weight(&self) -> i64 {
        self.claimed + i64::try_from(self.waits.len()).unwrap_or(0)
    }
}

impl<'a> Work<'a> {
    pub(super) fn shown(
        self,
        user_id: &'a str,
        name: Option<&'a str>,
        all_claimed: i64,
    ) -> ListedStaffMember<'a> {
        ListedStaffMember {
            user_id,
            name: name.or(self.kept_name),
            claimed: self.claimed,
            closed: self.closed,
            first_responses: self.waits.len(),
            share: share(self.claimed, all_claimed).unwrap_or(0.0),
            first_response_median_sec: median(self.waits),
        }
    }
}

/// What the tickets of the period tell of those who answer them.
pub(super) struct Team<'a> {
    pub(super) members: Vec<(&'a str, Work<'a>)>,
    place_of: HashMap<&'a str, usize>,
    /// The tickets opened at each hour and how long they waited, Monday first.
    pub(super) waits_by_hour: Vec<Vec<(i64, Vec<f64>)>>,
}

impl<'a> Team<'a> {
    pub(super) fn of(tickets: &'a [Ticket], zone: Tz) -> Self {
        let mut team = Self {
            members: Vec::new(),
            place_of: HashMap::new(),
            waits_by_hour: vec![vec![(0, Vec::new()); 24]; 7],
        };
        for ticket in tickets {
            let wait = ticket.first_wait();
            if let Some(id) = ticket.claimed_by_id.as_deref() {
                team.work_of(id, ticket.claimed_by_name.as_deref()).claimed += 1;
            }
            if let Some(id) = ticket.closed_by_id.as_deref() {
                team.work_of(id, ticket.closed_by_name.as_deref()).closed += 1;
            }
            if let (Some(id), Some(wait)) = (ticket.first_responder_id.as_deref(), wait) {
                team.work_of(id, None).waits.push(wait);
            }
            let (day, _, hour) = slot_of(ticket.created_at, zone);
            let weekday = day.weekday().num_days_from_monday() as usize;
            let slot = &mut team.waits_by_hour[weekday][hour];
            slot.0 += 1;
            slot.1.extend(wait);
        }
        team
    }

    /// The work of the member `id`, begun when they are met.
    fn work_of(&mut self, id: &'a str, kept_name: Option<&'a str>) -> &mut Work<'a> {
        let place = *self.place_of.entry(id).or_insert_with(|| {
            let work = Work {
                kept_name,
                ..Default::default()
            };
            self.members.push((id, work));
            self.members.len() - 1
        });
        &mut self.members[place].1
    }
}
