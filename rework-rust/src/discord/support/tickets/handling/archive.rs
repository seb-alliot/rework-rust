//! « Archive » and « Take out of the archives », under a closed ticket.
// Bot: ticketService.ts, `handleTicketButton`, actions `archive` and `unarchive`.
use runique::prelude::tracing;

use super::{actor, for_staff};
use crate::answers::{tell, tell_text};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use guild_tickets::{
    cycle::{NotDone, ending::archiving},
    records::journal::{self, Event},
};

pub async fn archive(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_archive_staff_only").await? else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    // It tells the journal itself.
    if let Err(why) = archiving::archive(&call.engine, here.ticket, &actor(call)).await {
        return tell_failure(call, &why).await;
    }
    let category = here.settings.ticket_archive_category_id;
    let told = if category.is_some_and(|id| !id.is_empty()) {
        "y3_ticket_archived_in_category"
    } else {
        "y3_ticket_archived_no_category"
    };
    tell_text(call, told).await
}

pub async fn unarchive(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_unarchive_staff_only").await? else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let actor = actor(call);
    match archiving::unarchive(&call.engine, here.ticket, &actor).await {
        Ok(ticket) => {
            journal::tell_ticket_event(&call.engine, &ticket, &actor, Event::Unarchived).await;
            tell_text(call, "y3_ticket_unarchived_reply").await
        }
        Err(why) => tell_failure(call, &why).await,
    }
}

/// The reasons aren't written for the staff: they are only logged.
async fn tell_failure(call: &ComponentCall, why: &NotDone) -> Result<(), Failed> {
    tracing::error!(%why, "ticket non archivé ou non désarchivé");
    let told = said(call.lang, "y3_ticket_operation_failed");
    tell(call, format!("❌ {told}")).await
}
