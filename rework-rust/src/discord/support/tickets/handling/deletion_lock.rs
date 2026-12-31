//! Keeping a closed ticket from deletion, or no longer.
// Bot: ticketService.ts, `handleTicketButton`, actions `lock` and `unlock`;
// ticketLifecycleService.ts, `DELETION_LOCK_DURATIONS`.
use runique::chrono::TimeDelta;

use super::{actor, for_staff, ticket_of_form};
use crate::{
    answers::{UNKNOWN_TO_FORM, tell, tell_text},
    ticket_here::TicketHere,
};
use base_database::db::now;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, TextField},
    sending::calls::{Call, ComponentCall, FormCall},
};
use entities_support::ticket::Model;
use guild_tickets::{
    cycle::{
        channel::ticket_channel::place_of, ending::deletion_locks, finding::home_of,
        staff_work::buttons::refresh_closed,
    },
    records::journal,
};

const DURATION: &str = "duration";
const REASON: &str = "reason";

const FOR_GOOD: &str = "permanent";
/// How long a lock may hold, in days; without an end for the last one.
pub(crate) const DURATIONS: [(&str, Option<i64>); 4] = [
    ("7d", Some(7)),
    ("30d", Some(30)),
    ("90d", Some(90)),
    (FOR_GOOD, None),
];
const USUAL: &str = "30d";

/// Asks how long and why.
pub async fn ask(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_lock_staff_only").await? else {
        return Ok(());
    };
    let told = |name: &str| said(call.lang, &format!("y3_ticket_lock_modal_{name}"));
    let known = DURATIONS.map(|(name, _)| name).join(", ");
    let known = [("values", known.as_str())];
    let duration = TextField::line(DURATION)
        .hint(said_with(
            call.lang,
            "y3_ticket_lock_modal_duration_ph",
            &known,
        ))
        .holding(USUAL)
        .at_most(16);
    let reason = TextField::paragraph(REASON)
        .optional()
        .hint(told("reason_ph"))
        .at_most(400);
    let name = format!("modal:ticket:lock:{}", here.ticket.id);
    let form = Form::new(name, told("title"))
        .with(told("duration"), duration)
        .with(told("reason"), reason);
    call.open_form(&form).await
}

pub async fn lock(call: &FormCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let here = TicketHere::named(call, ticket_of_form(call), UNKNOWN_TO_FORM).await?;
    let Some(here) = here else {
        return Ok(());
    };
    let sent = call.text(DURATION).unwrap_or_default();
    let sent = sent.trim().to_lowercase();
    let sent = if sent.is_empty() { FOR_GOOD } else { &sent };
    let Some((name, days)) = DURATIONS.into_iter().find(|(name, _)| *name == sent) else {
        let known = DURATIONS.map(|(name, _)| format!("`{name}`")).join(", ");
        let known = [("values", known.as_str())];
        return tell(
            call,
            said_with(call.lang, "y3_ticket_unknown_duration", &known),
        )
        .await;
    };
    let until = days.map(|days| now() + TimeDelta::days(days));
    let reason = call.text(REASON).map(str::trim);
    let reason = reason.filter(|reason| !reason.is_empty());
    let kept = reason.map(str::to_string);
    let ticket = deletion_locks::lock(&call.engine, here.ticket, &actor(call), until, kept).await?;
    refresh(call, &ticket).await;

    let length = format!("y5_ticketLifecycleService_duration_{name}");
    let length = said(call.lang, &length);
    let length = [("duration", length.as_str())];
    let mut told = said_with(call.lang, "y3_ticket_locked_reply", &length);
    if let Some(reason) = reason {
        let reason = [("reason", reason)];
        told.push('\n');
        told.push_str(&said_with(call.lang, "y3_ticket_reason_motive", &reason));
    }
    tell(call, told).await
}

pub async fn unlock(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_unlock_staff_only").await? else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let ticket = deletion_locks::unlock(&call.engine, here.ticket, &actor(call)).await?;
    refresh(call, &ticket).await;
    tell_text(call, "y3_ticket_unlocked_reply").await
}

/// Shows on the buttons of the ticket whether it can be deleted.
pub(crate) async fn refresh(call: &Call, ticket: &Model) {
    if let Some(channel_id) = place_of(ticket) {
        let lang = journal::spoken(&call.engine, home_of(ticket)).await;
        refresh_closed(channel_id, ticket, &lang).await;
    }
}
