//! Closing a ticket.
// Bot: ticketService.ts, `closeTicket`.
use runique::prelude::*;

use crate::{
    cycle::{
        Actor,
        channel::{notices, ticket_channel, welcome},
        ending::satisfaction_survey,
        finding::home_of,
        forget_automations, told,
    },
    records::journal::{self, Event},
    setup::settings::TicketSettings,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{db::now, server_part::ServerPart};
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};

/// Closes the ticket: its member no longer sees the channel, the staff may open it
/// again, archive it or delete it from there. Gives the ticket, already closed or
/// not; `None` for one that is gone. Who calls checks the rights, and that the
/// ticket is of the server.
pub async fn close(
    engine: &AEngine,
    ticket_id: &str,
    actor: &Actor<'_>,
) -> Result<Option<Model>, DbErr> {
    let db = &engine.db;
    let found = search!(Entity => Id eq ticket_id).first(db).await?;
    let Some(before) = found else {
        return Ok(None);
    };
    if before.status == TicketStatus::Closed {
        return Ok(Some(before));
    }
    let Some(settings) = TicketSettings::of_server(db, home_of(&before)).await? else {
        return Ok(None);
    };

    let mut closed = ActiveModel {
        status: Set(TicketStatus::Closed),
        closed_by_id: Set(Some(actor.id.to_string())),
        closed_by_name: Set(Some(actor.username.to_string())),
        closed_at: Set(Some(now())),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    forget_automations(&mut closed);
    // Closed by the first of two only: the other would announce it again.
    let written = Entity::update_many()
        .set(closed)
        .filter(Column::Id.eq(ticket_id))
        .filter(Column::Status.ne(TicketStatus::Closed))
        .exec(db)
        .await?;
    let ticket = search!(Entity => Id eq ticket_id).first(db).await?;
    let Some(ticket) = ticket else {
        return Ok(None);
    };
    if written.rows_affected == 0 {
        return Ok(Some(ticket));
    }

    let lang = journal::spoken(engine, home_of(&ticket)).await;
    let channel = match ticket_channel::place_of(&before) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    if let Some(channel) = channel
        && (channel.is_text() || channel.is_thread())
    {
        ticket_channel::rename_by_state(&channel, &lang, false);
        ticket_channel::hide_from_opener(&channel, &ticket.user_id).await;
        welcome::close_welcome(&channel.id, &ticket, &lang, actor).await;
        notices::tell_closed(&channel.id, &ticket, &lang, actor).await;
        ticket_channel::close_thread(&ticket, &channel, &lang, true).await;
    }

    let log_channel = settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &lang, &ticket, actor, Event::Closed).await;
    let closed = BusinessEvent::TicketClosed {
        ticket: told(&ticket),
        closed_by_id: actor.id.to_string(),
        claimed_by_id: ticket.claimed_by_id.clone(),
        opened_at: ticket.created_at.and_utc().timestamp_millis(),
    };
    announce(&ticket.guild_id, &closed);
    if let Err(error) = satisfaction_survey::send(db, &ticket).await {
        tracing::error!(%error, "enquête de satisfaction non envoyée");
    }
    Ok(Some(ticket))
}
