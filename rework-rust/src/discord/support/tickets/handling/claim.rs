//! « Take care of it », under a ticket.
// Bot: ticketService.ts, `handleTicketButton`, action `claim`.
use runique::prelude::{DbErr, tracing};

use super::{actor, for_staff, staff_panel, tell_aside};
use crate::{
    answers::tell,
    ticket_here::{TicketHere, is_admin},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{Call, ComponentCall},
};
use entities_support::ticket::Model;
use guild_tickets::{
    cycle::{
        finding::home_of,
        limits::quotas::{FullLoad, full_load},
        staff_work::claiming::{self, Obstacle},
        success,
    },
    records::journal::{self, Event},
};

pub async fn claim(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_claim_staff_only").await? else {
        return Ok(());
    };
    if let Some(why) = refusal(call, &here).await? {
        return tell(call, why).await;
    }
    let db = &call.engine.db;
    let TicketHere {
        ticket, settings, ..
    } = &here;
    let load = full_load(
        db,
        &ticket.guild_id,
        &call.user_id,
        &call.role_ids,
        settings,
    )
    .await?;
    if let Some(load) = load.as_ref().filter(|load| load.is_blocking) {
        let (current, most) = (load.current.to_string(), load.most.to_string());
        let values = [("current", current.as_str()), ("max", &most)];
        let why = said_with(call.lang, "y3_ticket_staff_load_block", &values);
        return tell(call, why).await;
    }

    call.update_later().await?;
    let actor = actor(call);
    let lang = journal::spoken(&call.engine, home_of(ticket)).await;
    let taken = claiming::take(&call.engine, ticket, settings, &lang, &actor).await?;
    let Some(taken) = taken else {
        let why = claiming::taken_first(db, &ticket.id, &call.lang).await?;
        return tell_aside(call, why).await;
    };
    if let Some(load) = load {
        warn_of_load(call, &load).await;
    }
    let title = said(lang, "y3_ticket_claimed_title");
    let told = said_with(lang, "y3_ticket_claimed_desc", &[("id", actor.id)]);
    let told = success(title, told).await;
    claiming::tell_in_channel(&taken, settings, &lang, &actor, told, Some(actor.id)).await;
    if let Err(failure) = show_panel(call, &taken).await {
        tracing::error!(%failure, "panneau du staff non envoyé après la prise en charge");
    }
    let log_channel = settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &lang, &taken, &actor, Event::Claimed).await;
    Ok(())
}

/// Why they may not take it, by the rules of the server for a ticket already taken.
async fn refusal(call: &Call, here: &TicketHere) -> Result<Option<String>, DbErr> {
    let (ticket, settings) = (&here.ticket, &here.settings);
    let db = &call.engine.db;
    let obstacle = claiming::obstacle(db, settings, ticket, &call.user_id, is_admin(call)).await?;
    let holder = ticket.claimed_by_id.as_deref().unwrap_or_default();
    Ok(obstacle.map(|obstacle| match obstacle {
        Obstacle::NotOpen => said(call.lang, "tkr_err_not_open"),
        Obstacle::Held => said_with(call.lang, "y3_ticket_claim_locked", &[("id", holder)]),
        Obstacle::AlreadyMine => said(call.lang, "y3_ticket_claim_already_yours"),
        Obstacle::LowerGrade => said(call.lang, "y3_ticket_overclaim_rank"),
    }))
}

/// The ticket is theirs all the same: a warning that isn't delivered is only logged.
async fn warn_of_load(call: &Call, load: &FullLoad) {
    let (count, most) = ((load.current + 1).to_string(), load.most.to_string());
    let values = [("count", count.as_str()), ("max", &most)];
    let warning = said_with(call.lang, "y3_ticket_staff_load_warn", &values);
    if let Err(failure) = tell_aside(call, warning).await {
        tracing::warn!(%failure, "avertissement de charge non remis");
    }
}

async fn show_panel(call: &Call, ticket: &Model) -> Result<(), Failed> {
    let panel = staff_panel::drawn(call, ticket).await?;
    call.follow_up_privately(&panel).await?;
    Ok(())
}
