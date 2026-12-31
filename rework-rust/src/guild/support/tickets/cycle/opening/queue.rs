//! A ticket without a place on Discord waits its turn: the bot opens it once a channel
//! or a thread is gone.
// Bot: ticketService.ts, `queueTicketWorkspace` and `alertStaffQueueStarted`.
use runique::{prelude::*, translation::tf};

use super::{
    capacity::{Full, Limit},
    order::{Order, Workspace},
    waiting::opened_on,
};
use crate::{
    cycle::{NotDone, embed, said, said_with},
    records::journal,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use entities_support::ticket::{Column, Entity, Model, TicketStatus};

/// Puts the ticket in the queue. One already there keeps its date, so its place.
pub(super) async fn wait(
    engine: &AEngine,
    order: &Order<'_>,
    full: Full,
) -> Result<Workspace, NotDone> {
    let db = &engine.db;
    let written = match &full.ticket_id {
        Some(ticket_id) => {
            search!(Entity => Id eq ticket_id.as_str())
                .first(db)
                .await?
        }
        None => None,
    };
    let queued_before = written.as_ref().or(order.existing);
    let queued_before = queued_before.and_then(|ticket| ticket.queued_at);
    let queued_at = queued_before.unwrap_or_else(now);
    let again = Order {
        existing: written.as_ref().or(order.existing),
        ..*order
    };
    let mut row = again.row(TicketStatus::Queued);
    row.queue_scope = Set(Some(full.scope.clone()));
    row.queued_at = Set(Some(queued_at));
    row.channel_id = Set(None);
    row.thread_id = Set(None);
    let ticket = again.save(engine, row).await?;

    // Bot: counted the queues of the whole network. The staff of a server wasn't told its own
    // began while another one had tickets waiting.
    let position = Entity::find()
        .filter(opened_on(order.guild_id))
        .filter(Column::Status.eq(TicketStatus::Queued))
        .filter(Column::QueuedAt.lte(queued_at))
        .count(db)
        .await?;
    if queued_before.is_none() {
        tracing::warn!(ticket_id = %ticket.id, scope = full.scope, position, "ticket en file d'attente");
        if position == 1 {
            alert_staff(order, full.limit).await;
        }
    }
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    let limit = full.limit.label(order.lang);
    let position = position.to_string();
    let values = [("limit", limit.as_str()), ("position", &position)];
    Ok(Workspace {
        ticket,
        told: said_with(order.lang, "y3_ticket_queued_message", &values),
    })
}

/// Tells the staff once, at the first ticket that waits: freeing a place is up to them.
async fn alert_staff(order: &Order<'_>, limit: Limit) {
    let log_channel = order.settings.ticket_log_channel_id.as_deref();
    let Some(channel_id) = log_channel.filter(|id| !id.is_empty()) else {
        return;
    };
    let lang = order.lang;
    let label = [("limit", &*limit.label(lang))];
    let what_to_do = said(
        lang,
        if limit == Limit::Threads {
            "y3_ticket_queue_alert_threads"
        } else {
            "y3_ticket_queue_alert_channels"
        },
    );
    let description = said_with(lang, "y3_ticket_queue_alert_desc", &label);
    let alert = embed(
        said(lang, "y3_ticket_queue_alert_title"),
        format!("{description}\n\n{what_to_do}"),
        journal::WARNING,
    );
    journal::write(channel_id, order.guild_id, alert).await;
}

/// Why there is no ticket, for a module that can't wait. The row written before its
/// thread goes: it would stay open without a place to write in.
pub(super) async fn without_waiting(engine: &AEngine, order: &Order<'_>, full: Full) -> NotDone {
    let known = order.existing.map(|ticket: &Model| ticket.id.as_str());
    let written = full.ticket_id.as_deref();
    if let Some(ticket_id) = written.filter(|id| Some(*id) != known) {
        let removed = Entity::delete_by_id(ticket_id).exec(&engine.db).await;
        if let Err(error) = removed {
            tracing::error!(%error, "ticket sans salon non retiré");
        }
    }
    NotDone::Refused(tf(
        "api.ticket_no_room",
        &[full.limit.label(order.lang).as_str()],
    ))
}
