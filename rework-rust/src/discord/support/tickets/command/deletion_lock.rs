//! `/ticket lock` and `/ticket unlock`: keeping the ticket from deletion, or no longer.
use runique::chrono::TimeDelta;

use crate::{
    answers::{tell, tell_text},
    handling::{
        actor,
        deletion_lock::{DURATIONS, refresh},
    },
    outside::begin,
    ticket_here::TicketHere,
};
use base_database::db::now;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use guild_tickets::cycle::ending::deletion_locks;

pub async fn lock(call: &CommandCall, here: TicketHere) -> Result<(), Failed> {
    if !begin(call, &here).await? {
        return Ok(());
    }
    let asked = call.text("duree").unwrap_or_default();
    let Some((name, days)) = DURATIONS.into_iter().find(|(name, _)| *name == asked) else {
        let known = DURATIONS.map(|(name, _)| name).join(", ");
        let known = [("values", known.as_str())];
        let why = said_with(call.lang, "c7_ticket_lock_err_duration", &known);
        return tell(call, why).await;
    };
    let until = days.map(|days| now() + TimeDelta::days(days));
    let reason = call.text("raison").map(str::trim);
    let reason = reason.filter(|reason| !reason.is_empty());
    let reason = reason.map(str::to_string);
    let actor = actor(call);
    let ticket = deletion_locks::lock(&call.engine, here.ticket, &actor, until, reason).await?;
    refresh(call, &ticket).await;

    let duration = format!("y5_ticketLifecycleService_duration_{name}");
    let duration = said(call.lang, &duration);
    let duration = [("duration", duration.as_str())];
    tell(
        call,
        said_with(call.lang, "c7_ticket_lock_success", &duration),
    )
    .await
}

pub async fn unlock(call: &CommandCall, here: TicketHere) -> Result<(), Failed> {
    if !begin(call, &here).await? {
        return Ok(());
    }
    let ticket = deletion_locks::unlock(&call.engine, here.ticket, &actor(call)).await?;
    refresh(call, &ticket).await;
    tell_text(call, "c7_ticket_unlock_success").await
}
