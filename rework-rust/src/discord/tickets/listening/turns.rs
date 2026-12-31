//! Who wrote last in a ticket, and when the staff first answered: what says that it waits
//! for the staff, and what its delays are counted from.
// Bot: ticketService.ts, `recordTicketFirstResponse`, `recordTicketTurn` and
// `publishTicketMessage`; tickets.module.ts, `message:new`.
use runique::prelude::*;
use twilight_model::gateway::payload::incoming::MessageCreate;

use super::{is_under_way, messages::Author};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_writing::format::created_at_of_id;
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};
use guild_tickets::cycle::{forget_close_request, own_channel};

pub async fn note(
    db: &ADb,
    ticket: &Model,
    message: &MessageCreate,
    author: Author,
) -> Result<(), DbErr> {
    match author {
        Author::Opener => opener_wrote(db, ticket, message).await?,
        Author::Staff => staff_wrote(db, ticket, message).await?,
        // Bot: whoever isn't the opener counted as the staff. A friend let in stopped the
        // reminders and the delay of the first answer.
        Author::Guest => {}
    }
    tell(ticket, message);
    Ok(())
}

/// Tells the message to who listens to the tickets.
pub fn tell(ticket: &Model, message: &MessageCreate) {
    let told = BusinessEvent::TicketMessage {
        ticket_id: ticket.id.to_string(),
        message_id: message.id.to_string(),
        author_id: message.author.id.to_string(),
        user_id: ticket.user_id.clone(),
        anonymous: ticket.is_anonymous,
        channel_id: own_channel(ticket).map(str::to_string),
    };
    announce(&ticket.guild_id, &told);
}

/// The member wrote: it is up to the staff. What waited for an answer of theirs got one.
async fn opener_wrote(db: &ADb, ticket: &Model, message: &MessageCreate) -> Result<(), DbErr> {
    let mut written = member_wrote_at(message);
    forget_close_request(&mut written);
    if ticket.inactivity_alert_sent && is_under_way(ticket) {
        written.inactivity_alert_sent = Set(false);
    }
    write(db, ticket, written).await
}

/// The same for a message relayed from their private messages.
pub async fn member_was_relayed(
    db: &ADb,
    ticket: &Model,
    message: &MessageCreate,
) -> Result<(), DbErr> {
    write(db, ticket, member_wrote_at(message)).await
}

fn member_wrote_at(message: &MessageCreate) -> ActiveModel {
    ActiveModel {
        last_member_message_at: Set(Some(sent_at(message))),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    }
}

async fn write(db: &ADb, ticket: &Model, written: ActiveModel) -> Result<(), DbErr> {
    Entity::update_many()
        .set(written)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}

async fn staff_wrote(db: &ADb, ticket: &Model, message: &MessageCreate) -> Result<(), DbErr> {
    let sent_at = sent_at(message);
    if ticket.first_response_at.is_none() {
        let first = ActiveModel {
            first_response_at: Set(Some(sent_at)),
            first_responder_id: Set(Some(message.author.id.to_string())),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        };
        // Of two answers at once, one is the first.
        Entity::update_many()
            .set(first)
            .filter(Column::Id.eq(ticket.id.as_str()))
            .filter(Column::FirstResponseAt.is_null())
            .exec(db)
            .await?;
    }
    if !is_under_way(ticket) {
        return Ok(());
    }
    let last = ActiveModel {
        last_staff_message_at: Set(Some(sent_at)),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(last)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .filter(Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
        .exec(db)
        .await?;
    Ok(())
}

fn sent_at(message: &MessageCreate) -> NaiveDateTime {
    created_at_of_id(&message.id.to_string()).unwrap_or_else(now)
}
