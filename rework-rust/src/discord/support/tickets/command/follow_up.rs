//! `/ticket pause`, `resume`, `note` and `rate`.
use runique::prelude::NaiveDateTime;

use crate::{
    answers::{tell, tell_text},
    outside::begin,
    ticket_here::TicketHere,
};
use discord_shared::{checks::failures::Failed, language::said_with, sending::calls::CommandCall};
use guild_tickets::cycle::{ending::satisfaction_survey, limits::pauses, staff_work::staff_notes};

/// How long a pause holds when nothing is said.
const WITHOUT_END: &str = "indefinite";
/// What is typed to remove the note.
const NOTHING: &str = "-";

pub async fn pause(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    let lasts = call.text("duree").unwrap_or(WITHOUT_END);
    let db = &call.engine.db;
    let Some(until) = pauses::pause(db, &here.ticket.id, lasts, &call.user_id).await? else {
        return tell_text(call, "c7_ticket_pause_success_indefinite").await;
    };
    let until = date(until);
    let until = [("until", until.as_str())];
    tell(
        call,
        said_with(call.lang, "c7_ticket_pause_success", &until),
    )
    .await
}

pub async fn resume(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    pauses::resume(&call.engine.db, &here.ticket.id).await?;
    tell_text(call, "c7_ticket_resume_success").await
}

/// Shows the note of the staff, writes it, or removes it.
pub async fn note(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    let ticket = &here.ticket;
    let Some(typed) = call.text("texte") else {
        let kept = ticket.staff_note.as_deref();
        let Some(kept) = kept.filter(|note| !note.is_empty()) else {
            return tell_text(call, "c7_ticket_note_empty").await;
        };
        let at = ticket.staff_note_at.map(date).unwrap_or_default();
        let by = ticket.staff_note_by_id.as_deref().unwrap_or("?");
        // The note last: it may hold braces.
        let values = [("by", by), ("at", at.as_str()), ("note", kept)];
        return tell(call, said_with(call.lang, "c7_ticket_note_show", &values)).await;
    };
    let is_removed = typed.trim() == NOTHING;
    let note = if is_removed { "" } else { typed };
    staff_notes::write(&call.engine.db, &ticket.id, note, &call.user_id).await?;
    let told = if is_removed {
        "c7_ticket_note_cleared"
    } else {
        "c7_ticket_note_saved"
    };
    tell_text(call, told).await
}

/// Sends its member the question of what they thought of it.
pub async fn ask_for_mark(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    satisfaction_survey::send(&call.engine.db, &here.ticket).await?;
    tell_text(call, "c7_ticket_rate_success").await
}

fn date(date: NaiveDateTime) -> String {
    format!("<t:{}:f>", date.and_utc().timestamp())
}
