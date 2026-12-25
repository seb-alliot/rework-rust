//! The tickets of the period, read in the database.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::service_clock::{Objectives, Ticket};
use entities_servers::guild;
use entities_support::{
    ticket::{self, TicketStatus},
    ticket_satisfaction as rating,
};

/// The tickets a period reads at most.
const MOST_TICKETS: u64 = 20_000;

/// The delays the server set for its support. They are its own, even inside
/// a network.
pub(super) async fn objectives(db: &ADb, guild_id: &str) -> Result<Objectives, DbErr> {
    let set = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::TicketSlaFirstResponseMinutes,
            guild::Column::TicketSlaResolutionHours,
        ])
        .into_tuple::<(Option<i32>, Option<i32>)>()
        .one(db)
        .await?;
    let (minutes, hours) = set.unwrap_or_default();
    Ok(Objectives::of(minutes, hours))
}

/// The tickets opened since `since`, without the requests still waiting for
/// approval and those refused.
pub(super) async fn opened_since(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
) -> Result<Vec<Ticket>, DbErr> {
    type Row = (
        TicketStatus,
        NaiveDateTime,
        Option<NaiveDateTime>,
        Option<String>,
        Option<NaiveDateTime>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<Vec<String>>,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
        i32,
    );
    let rows = ticket::Entity::find()
        .select_only()
        .columns([
            ticket::Column::Status,
            ticket::Column::CreatedAt,
            ticket::Column::FirstResponseAt,
            ticket::Column::FirstResponderId,
            ticket::Column::ClosedAt,
            ticket::Column::ClaimedById,
            ticket::Column::ClaimedByName,
            ticket::Column::TicketTypeLabel,
            ticket::Column::Tags,
            ticket::Column::LastMemberMessageAt,
            ticket::Column::LastStaffMessageAt,
            ticket::Column::StaffReminderCount,
        ])
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::CreatedAt.gte(since))
        .filter(ticket::Column::Status.ne(TicketStatus::Pending))
        .filter(ticket::Column::Status.ne(TicketStatus::Rejected))
        .limit(MOST_TICKETS)
        .into_tuple::<Row>()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| Ticket {
            status: Some(row.0),
            created_at: row.1,
            first_response_at: row.2,
            first_responder_id: row.3,
            closed_at: row.4,
            claimed_by_id: row.5,
            claimed_by_name: row.6,
            type_label: row.7,
            tags: row.8.unwrap_or_default(),
            last_member_message_at: row.9,
            last_staff_message_at: row.10,
            staff_reminders: row.11,
        })
        .collect())
}

/// When the tickets closed since `since` were opened, and closed.
pub(super) async fn closed_since(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
) -> Result<Vec<(NaiveDateTime, NaiveDateTime)>, DbErr> {
    let rows = ticket::Entity::find()
        .select_only()
        .columns([ticket::Column::CreatedAt, ticket::Column::ClosedAt])
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::ClosedAt.gte(since))
        .limit(MOST_TICKETS)
        .into_tuple::<(NaiveDateTime, Option<NaiveDateTime>)>()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(created_at, closed_at)| Some((created_at, closed_at?)))
        .collect())
}

/// The tickets the staff is working on.
pub(super) async fn active_now(db: &ADb, data_id: &str) -> Result<Vec<Ticket>, DbErr> {
    type Row = (
        TicketStatus,
        NaiveDateTime,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
        Option<String>,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
    );
    let active = Condition::any()
        .add(ticket::Column::Status.eq(TicketStatus::Open))
        .add(ticket::Column::Status.eq(TicketStatus::Claimed));
    let rows = ticket::Entity::find()
        .select_only()
        .columns([
            ticket::Column::Status,
            ticket::Column::CreatedAt,
            ticket::Column::FirstResponseAt,
            ticket::Column::ClosedAt,
            ticket::Column::ClaimedById,
            ticket::Column::LastMemberMessageAt,
            ticket::Column::LastStaffMessageAt,
        ])
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(active)
        .limit(MOST_TICKETS)
        .into_tuple::<Row>()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| Ticket {
            status: Some(row.0),
            created_at: row.1,
            first_response_at: row.2,
            closed_at: row.3,
            claimed_by_id: row.4,
            last_member_message_at: row.5,
            last_staff_message_at: row.6,
            ..Default::default()
        })
        .collect())
}

/// The notes members gave since `since`, with the staff member each is for.
pub(super) async fn ratings_since(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
) -> Result<Vec<(i32, Option<String>, NaiveDateTime)>, DbErr> {
    rating::Entity::find()
        .select_only()
        .columns([
            rating::Column::Rating,
            rating::Column::StaffId,
            rating::Column::CreatedAt,
        ])
        .filter(rating::Column::GuildId.eq(data_id))
        .filter(rating::Column::CreatedAt.gte(since))
        .limit(MOST_TICKETS)
        .into_tuple()
        .all(db)
        .await
}
