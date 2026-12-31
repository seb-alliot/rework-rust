//! Keeping a ticket from deletion: nobody deletes it while the lock holds, from Discord or
//! from the dashboard. [`crate::cycle::staff_work::buttons::is_kept`] tells whether it holds.
// Bot: ticketLifecycleService.ts, `lockTicketDeletion` and `unlockTicketDeletion`.
use runique::prelude::*;

use crate::{
    cycle::Actor,
    records::journal::{self, Event},
};
use base_bot::told::live_updates::{self, tell_pages};
use entities_support::ticket::{ActiveModel, Model};

/// Keeps the ticket until then, for good without an end.
pub async fn lock(
    engine: &AEngine,
    ticket: Model,
    actor: &Actor<'_>,
    until: Option<NaiveDateTime>,
    reason: Option<String>,
) -> Result<Model, DbErr> {
    let mut locked: ActiveModel = ticket.into();
    locked.deletion_locked = Set(true);
    locked.deletion_locked_until = Set(until);
    locked.deletion_locked_by_id = Set(Some(actor.id.to_string()));
    locked.deletion_locked_by_name = Set(Some(actor.username.to_string()));
    locked.deletion_lock_reason = Set(reason);
    let ticket = locked.update(&engine.db).await?;
    tell(engine, &ticket, actor, Event::Locked(until)).await;
    Ok(ticket)
}

pub async fn unlock(engine: &AEngine, ticket: Model, actor: &Actor<'_>) -> Result<Model, DbErr> {
    let mut unlocked: ActiveModel = ticket.into();
    unlocked.deletion_locked = Set(false);
    unlocked.deletion_locked_until = Set(None);
    unlocked.deletion_locked_by_id = Set(None);
    unlocked.deletion_locked_by_name = Set(None);
    unlocked.deletion_lock_reason = Set(None);
    let ticket = unlocked.update(&engine.db).await?;
    tell(engine, &ticket, actor, Event::Unlocked).await;
    Ok(ticket)
}

async fn tell(engine: &AEngine, ticket: &Model, actor: &Actor<'_>, event: Event<'_>) {
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    journal::tell_ticket_event(engine, ticket, actor, event).await;
}
