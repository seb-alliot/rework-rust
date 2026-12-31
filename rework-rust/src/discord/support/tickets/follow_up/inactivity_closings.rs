//! Closing the tickets whose member was reminded, and didn't answer in time.
// Bot: ticketCloseRequestService.ts, `processInactivityClosures`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};

use super::{close_by_itself, followed};
use base_database::db::now;
use entities_servers::guild;
use entities_support::ticket::{Column, Model};
use guild_tickets::{cycle::limits::pauses, records::journal};

pub(super) async fn close_left_alone(engine: &AEngine) -> Result<(), DbErr> {
    let asked = Condition::all()
        .add(guild::Column::TicketInactivityEnabled.eq(true))
        .add(guild::Column::TicketInactivityCloseEnabled.eq(true));
    let wanted = Condition::all()
        .add(Column::InactivityAlertSent.eq(true))
        .add(Column::InactivityAlertAt.is_not_null())
        .add(pauses::not_paused());
    for server in followed(engine, asked, wanted).await? {
        let left_for = TimeDelta::hours(i64::from(server.settings.ticket_inactivity_close_hours));
        let due: Vec<&Model> = server
            .tickets
            .iter()
            .filter(|ticket| is_left_alone(ticket, left_for))
            .collect();
        if due.is_empty() {
            continue;
        }
        let lang = journal::spoken(engine, &server.guild_id).await;
        for ticket in due {
            close_by_itself(engine, ticket, lang).await;
        }
    }
    Ok(())
}

/// Reminded for as long as `left_for`, without a word of its member since.
fn is_left_alone(ticket: &Model, left_for: TimeDelta) -> bool {
    let Some(reminded_at) = ticket.inactivity_alert_at else {
        return false;
    };
    let answered_at = ticket.last_member_message_at;
    let is_answered = answered_at.is_some_and(|answered_at| answered_at > reminded_at);
    !is_answered && now() >= reminded_at + left_for
}
