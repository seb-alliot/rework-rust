//! What becomes of a request to close a ticket: its member or the staff answers it, or
//! nobody does in time. The request itself is in `guild_tickets::cycle::ending::close_requests`.
// Bot: ticketCloseRequestService.ts, `handleCloseRequestButton`, `processCloseRequests`.
use runique::{prelude::*, sea_orm::Condition};

use super::{close_by_itself, is_followed};
use crate::{
    answers::{UNKNOWN_TO_BUTTON, tell_text},
    ticket_here::TicketHere,
};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed, language::said_with, sending::calls::ComponentCall,
};
use entities_support::ticket::{Column, Entity, TicketStatus};
use guild_tickets::{
    cycle::{
        Actor,
        ending::{
            close_requests::{ACCEPT, KEEP, is_overdue, withdraw},
            closing,
        },
        finding::home_of,
        limits::pauses,
    },
    records::journal,
};

/// « Accept and close », or « Keep open ».
pub async fn answer(call: &ComponentCall) -> Result<(), Failed> {
    let accepted = call.custom_id.strip_prefix(ACCEPT);
    let Some(ticket_id) = accepted.or_else(|| call.custom_id.strip_prefix(KEEP)) else {
        return Ok(());
    };
    let Some(here) = TicketHere::named(call, ticket_id, UNKNOWN_TO_BUTTON).await? else {
        return Ok(());
    };
    if !here.is_opener(call) && !here.is_staff(call) {
        return tell_text(call, "tkr_err_not_opener").await;
    }
    let engine = &call.engine;
    // Of two answers at once, one counts.
    if !withdraw(&engine.db, &here.ticket).await? {
        return tell_text(call, "tkr_err_stale").await;
    }

    let lang = journal::spoken(engine, home_of(&here.ticket)).await;
    let said = if accepted.is_some() {
        "tkr_accepted"
    } else {
        "tkr_kept"
    };
    let user = format!("<@{}>", call.user_id);
    let said = Message::text(said_with(lang, said, &[("user", &user)]));
    call.update(said.with_components(Vec::new())).await?;
    if accepted.is_some() {
        let actor = Actor {
            id: &call.user_id,
            username: &call.user.name,
        };
        closing::close(engine, ticket_id, &actor).await?;
    }
    Ok(())
}

/// Closes the tickets whose request was left unanswered.
pub(super) async fn close_unanswered(engine: &AEngine) -> Result<(), DbErr> {
    let asked = Condition::all()
        .add(Column::CloseRequestedAt.is_not_null())
        .add(Column::CloseRequestAutoHours.is_not_null())
        .add(pauses::not_paused());
    let asked = Entity::find()
        .filter(Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
        .filter(asked)
        .all(&engine.db)
        .await?;
    for ticket in &asked {
        if !is_overdue(ticket) {
            continue;
        }
        let guild_id = home_of(ticket);
        // Its member may have answered since the tickets were read.
        if !is_followed(engine, guild_id).await? || !withdraw(&engine.db, ticket).await? {
            continue;
        }
        let lang = journal::spoken(engine, guild_id).await;
        close_by_itself(engine, ticket, lang).await;
    }
    Ok(())
}
