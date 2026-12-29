//! The queues of work, and the search.
use runique::sea_orm::Condition;
use runique::{db::sql_dialect::like_pattern, prelude::*};

use super::listed_ticket::{member_wrote_last, tagged};
use crate::quality::statistics::Objectives;
use entities_support::ticket::{Column, TicketStatus};

#[derive(Clone, Copy)]
pub(super) enum View {
    Open,
    Unassigned,
    Mine,
    WaitingStaff,
    Breached,
    Pending,
    Closed,
    All,
}

impl View {
    /// Those the page shows a count beside.
    pub(super) const COUNTED: [(&'static str, Self); 6] = [
        ("open", Self::Open),
        ("unassigned", Self::Unassigned),
        ("mine", Self::Mine),
        ("waiting_staff", Self::WaitingStaff),
        ("breached", Self::Breached),
        ("pending", Self::Pending),
    ];

    /// The view named, the open tickets when there is no such view.
    pub(super) fn named(name: &str) -> Self {
        match name {
            "closed" => Self::Closed,
            "all" => Self::All,
            _ => Self::COUNTED
                .iter()
                .find(|(known, _)| *known == name)
                .map_or(Self::Open, |(_, view)| *view),
        }
    }

    /// The tickets of the view, among those of the server.
    // Bot: ticketHelpdesk.ts, `viewWhere`.
    pub(super) fn tickets(
        self,
        my_id: &str,
        objectives: &Objectives,
        now: NaiveDateTime,
    ) -> Condition {
        let with = |statuses: &[TicketStatus]| {
            Condition::all().add(Column::Status.is_in(statuses.iter().cloned()))
        };
        let active = || with(&[TicketStatus::Open, TicketStatus::Claimed]);
        match self {
            Self::Open => active(),
            Self::Unassigned => with(&[TicketStatus::Open]).add(Column::ClaimedById.is_null()),
            Self::Mine => active().add(Column::ClaimedById.eq(my_id)),
            Self::WaitingStaff => active().add(
                Condition::any()
                    .add(Column::LastStaffMessageAt.is_null())
                    .add(member_wrote_last()),
            ),
            Self::Breached => {
                // Without any objective, nothing is late: an empty choice
                // would hold every ticket.
                let mut late = Condition::any().add(Column::Id.is_null());
                if let Some(delay) = objectives.first_response {
                    let unanswered = Condition::all()
                        .add(Column::FirstResponseAt.is_null())
                        .add(Column::CreatedAt.lt(now - delay));
                    late = late.add(unanswered);
                }
                if let Some(delay) = objectives.resolution {
                    late = late.add(Column::CreatedAt.lt(now - delay));
                }
                active().add(late)
            }
            Self::Pending => with(&[TicketStatus::Pending]),
            Self::Closed => with(&[TicketStatus::Closed, TicketStatus::Archived]),
            Self::All => Condition::all(),
        }
    }
}

/// The tickets a search finds: by who opened them, why, or by tag.
pub(super) fn search_condition(searched: &str) -> Condition {
    if searched.is_empty() {
        return Condition::all();
    }
    let like = like_pattern("%", searched, "%");
    Condition::any()
        .add(Column::Username.ilike(like.clone()))
        .add(Column::Reason.ilike(like))
        .add(Column::UserId.eq(searched))
        .add(tagged(searched.to_lowercase()))
}
