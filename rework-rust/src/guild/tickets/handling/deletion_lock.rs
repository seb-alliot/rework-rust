//! `POST /tickets/{ticket_id}/lock` and `/unlock`: a ticket nobody may delete
//! while the lock holds, from Discord or from the dashboard.
use chrono::TimeDelta;
use runique::prelude::serde_json::{self, Value, json};
use runique::{axum::body::Bytes, http::request::Request as Page, prelude::*, translation::t};

use super::one_ticket::{Actor, TicketInPath, find_ticket, ticket_as_json};
use crate::{
    enter,
    formulaires::DeletionLock,
    records::journal::{self, Event},
};
use base::{
    bot::told::live_updates::{self, tell_pages},
    cache::shared_with_bot::forget_server_at_once,
    common::{database::db::now, web::response::Failure},
};
use entities_support::ticket;
use form_shared::sent_columns::checked;
use guild_core::access::InGuild;

/// How the member is named when their session has no name.
const UNNAMED: &str = "Staff";

/// `POST /tickets/{ticket_id}/lock`, with `durationMs` (none: no end) and a
/// `reason`. For administrators.
pub async fn lock(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    body: Bytes,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let ticket = find_ticket(db, &data_id, ticket_id).await?;
    let sent: Value = serde_json::from_slice(&body).unwrap_or_default();
    let reason = sent["reason"].as_str().map(str::trim);
    let reason = reason.filter(|reason| !reason.is_empty());
    let reason = reason.map(str::to_string);
    lock_ticket(
        &engine,
        &member,
        ticket,
        sent["durationMs"].as_f64(),
        reason,
    )
    .await
}

/// The same from the form of the page.
pub async fn lock_sent(
    engine: &AEngine,
    member: &InGuild,
    ticket_id: String,
    sent: DeletionLock,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, member).await?;
    let form = checked(sent, request).await?;
    let ticket = find_ticket(db, &data_id, ticket_id).await?;
    lock_ticket(engine, member, ticket, form.lasts(), form.reason()).await
}

/// Locks `ticket` for `lasts` milliseconds, for good without any.
async fn lock_ticket(
    engine: &AEngine,
    member: &InGuild,
    ticket: ticket::Model,
    lasts: Option<f64>,
    reason: Option<String>,
) -> Result<Response, Failure> {
    let until = match lasts.filter(|lasts| *lasts > 0.0) {
        // A length no date can hold: the bot fails on it too.
        Some(lasts) => Some(end_after(lasts).ok_or_else(lock_failure)?),
        None => None,
    };
    let session = &member.session;
    let actor = Actor::signed_in(&session.user_id, &session.username, UNNAMED);

    // Bot: ticketLifecycleService.ts, `lockTicketDeletion`.
    let mut locked: ticket::ActiveModel = ticket.into();
    locked.deletion_locked = Set(true);
    locked.deletion_locked_until = Set(until);
    locked.deletion_locked_by_id = Set(Some(actor.id.to_string()));
    locked.deletion_locked_by_name = Set(Some(actor.username.to_string()));
    locked.deletion_lock_reason = Set(reason);
    let ticket = locked.update(&engine.db).await?;

    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    let locked = Event::Locked(until);
    journal::tell_ticket_event(engine, &member.guild_id, &ticket, &actor, locked).await;
    Ok(Json(json!({ "success": true, "ticket": ticket_as_json(&ticket) })).into_response())
}

/// `POST /tickets/{ticket_id}/unlock`. For administrators.
pub async fn unlock(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let ticket = find_ticket(db, &data_id, ticket_id).await?;
    let session = &member.session;
    let actor = Actor::signed_in(&session.user_id, &session.username, UNNAMED);

    // Bot: ticketLifecycleService.ts, `unlockTicketDeletion`.
    let mut unlocked: ticket::ActiveModel = ticket.into();
    unlocked.deletion_locked = Set(false);
    unlocked.deletion_locked_until = Set(None);
    unlocked.deletion_locked_by_id = Set(None);
    unlocked.deletion_locked_by_name = Set(None);
    unlocked.deletion_lock_reason = Set(None);
    let ticket = unlocked.update(db).await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    journal::tell_ticket_event(&engine, &member.guild_id, &ticket, &actor, Event::Unlocked).await;
    Ok(Json(json!({ "success": true, "ticket": ticket_as_json(&ticket) })).into_response())
}

/// When a lock of `lasts` milliseconds ends; `None` beyond what a date holds.
fn end_after(lasts: f64) -> Option<NaiveDateTime> {
    // The last date JavaScript knows: a hundred million days from 1970.
    const LONGEST: f64 = 8.64e15;
    if lasts > LONGEST {
        return None;
    }
    let lasts = TimeDelta::try_milliseconds(lasts as i64)?;
    now().checked_add_signed(lasts)
}

fn lock_failure() -> Failure {
    let why = t("api.ticket_lock_failed");
    Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
}
