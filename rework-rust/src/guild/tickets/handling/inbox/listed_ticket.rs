//! A ticket as the inbox lists it.
use runique::prelude::Serialize;
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use crate::quality::statistics::{Clock, ClockState, Objectives, Ticket, clock};
use base_discord_people::present_members::WrittenAccounts;
use base_writing::format::IsoDate;
use entities_support::ticket::{Column, Entity, TicketStatus};
use sea_query::extension::postgres::PgFunc;

pub(super) const PICTURE: u16 = 64;

/// What the list shows of a ticket.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(super) struct Listed {
    id: String,
    origin_guild_id: Option<String>,
    pub(super) user_id: String,
    username: String,
    reason: String,
    pub(super) status: TicketStatus,
    pub(super) claimed_by_id: Option<String>,
    claimed_by_name: Option<String>,
    transcript_id: Option<String>,
    created_at: NaiveDateTime,
    ticket_type_label: Option<String>,
    priority: String,
    tags: Option<Vec<String>>,
    first_response_at: Option<NaiveDateTime>,
    closed_at: Option<NaiveDateTime>,
    last_member_message_at: Option<NaiveDateTime>,
    last_staff_message_at: Option<NaiveDateTime>,
    source: String,
    requester_email: Option<String>,
    mood_label: Option<String>,
    mood_score: Option<f64>,
    peak_toxicity: Option<f64>,
}

/// Two columns of the ticket compared, which a `Column` alone can't do.
pub(super) fn member_wrote_last() -> Expr {
    use sea_query::ExprTrait;

    let staff = Expr::col(Column::LastStaffMessageAt.as_column_ref());
    Expr::col(Column::LastMemberMessageAt.as_column_ref()).gt(staff)
}

/// Whether the ticket bears the tag.
pub(super) fn tagged(tag: String) -> Expr {
    use sea_query::ExprTrait;

    Expr::val(tag).eq(PgFunc::any(Expr::col(Column::Tags.as_column_ref())))
}

/// A status the list can be asked for; `None` for any other word.
pub(super) fn status_named(name: &str) -> Option<TicketStatus> {
    Some(match name {
        "PENDING" => TicketStatus::Pending,
        "QUEUED" => TicketStatus::Queued,
        "OPEN" => TicketStatus::Open,
        "CLAIMED" => TicketStatus::Claimed,
        "CLOSED" => TicketStatus::Closed,
        "REJECTED" => TicketStatus::Rejected,
        "ORPHANED" => TicketStatus::Orphaned,
        _ => return None,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownClock<'a> {
    pub status: &'a str,
    pub due_at: IsoDate,
    pub completed_at: Option<IsoDate>,
}

fn shown_clock(clock: Clock, done_at: Option<NaiveDateTime>) -> ShownClock<'static> {
    let status = match clock.state {
        ClockState::Met => "met",
        ClockState::Breached => "breached",
        ClockState::AtRisk => "at_risk",
        ClockState::Running => "running",
    };
    ShownClock {
        status,
        due_at: IsoDate(clock.due),
        completed_at: done_at.map(IsoDate),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownListedTicket<'a> {
    pub id: &'a str,
    /// The server of the network it was opened in.
    pub origin_guild_id: Option<&'a str>,
    pub user_id: &'a str,
    pub username: &'a str,
    pub reason: &'a str,
    pub status: &'a str,
    pub claimed_by_id: Option<&'a str>,
    pub claimed_by_name: Option<&'a str>,
    pub transcript_id: Option<&'a str>,
    pub created_at: IsoDate,
    pub ticket_type_label: Option<&'a str>,
    pub priority: &'a str,
    pub tags: &'a [String],
    pub first_response_at: Option<IsoDate>,
    pub closed_at: Option<IsoDate>,
    pub last_member_message_at: Option<IsoDate>,
    pub last_staff_message_at: Option<IsoDate>,
    pub source: &'a str,
    pub requester_email: Option<&'a str>,
    pub mood_label: Option<&'a str>,
    pub mood_score: Option<f64>,
    pub peak_toxicity: Option<f64>,
    pub user_avatar: Option<String>,
    pub claimed_by_avatar: Option<String>,
    pub waiting_on: Option<&'a str>,
    pub sla: ShownListedTicketSla<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownListedTicketSla<'a> {
    pub first_response: Option<ShownClock<'a>>,
    pub resolution: Option<ShownClock<'a>>,
    pub worst: Option<&'a str>,
}

impl Listed {
    pub(super) fn shown(
        &self,
        accounts: &WrittenAccounts,
        objectives: &Objectives,
        now: NaiveDateTime,
    ) -> ShownListedTicket<'_> {
        let measured = Ticket {
            status: Some(self.status.clone()),
            created_at: self.created_at,
            last_member_message_at: self.last_member_message_at,
            last_staff_message_at: self.last_staff_message_at,
            ..Default::default()
        };
        let waiting_on = if measured.waits_for_staff() {
            Some("staff")
        } else {
            measured.is_active().then_some("member")
        };
        let answer = clock(
            &measured,
            objectives.first_response,
            self.first_response_at,
            now,
        );
        let resolution = clock(&measured, objectives.resolution, self.closed_at, now);
        let is_any = |state: ClockState| {
            let clocks = [answer, resolution];
            clocks
                .into_iter()
                .flatten()
                .any(|clock| clock.state == state)
        };
        let worst = if is_any(ClockState::Breached) {
            Some("breached")
        } else if is_any(ClockState::AtRisk) {
            Some("at_risk")
        } else {
            (answer.is_some() || resolution.is_some()).then_some("ok")
        };
        let claimed_by = self.claimed_by_id.as_deref().filter(|id| !id.is_empty());
        ShownListedTicket {
            id: &self.id,
            origin_guild_id: self.origin_guild_id.as_deref(),
            user_id: &self.user_id,
            username: &self.username,
            reason: &self.reason,
            status: self.status.db_value(),
            claimed_by_id: self.claimed_by_id.as_deref(),
            claimed_by_name: self.claimed_by_name.as_deref(),
            transcript_id: self.transcript_id.as_deref(),
            created_at: IsoDate(self.created_at),
            ticket_type_label: self.ticket_type_label.as_deref(),
            priority: &self.priority,
            tags: self.tags.as_deref().unwrap_or_default(),
            first_response_at: self.first_response_at.map(IsoDate),
            closed_at: self.closed_at.map(IsoDate),
            last_member_message_at: self.last_member_message_at.map(IsoDate),
            last_staff_message_at: self.last_staff_message_at.map(IsoDate),
            source: &self.source,
            requester_email: self.requester_email.as_deref(),
            mood_label: self.mood_label.as_deref(),
            mood_score: self.mood_score,
            peak_toxicity: self.peak_toxicity,
            user_avatar: accounts.picture(&self.user_id),
            claimed_by_avatar: claimed_by.and_then(|id| accounts.picture(id)),
            waiting_on,
            sla: ShownListedTicketSla {
                first_response: answer.map(|clock| shown_clock(clock, self.first_response_at)),
                resolution: resolution.map(|clock| shown_clock(clock, self.closed_at)),
                worst,
            },
        }
    }
}
