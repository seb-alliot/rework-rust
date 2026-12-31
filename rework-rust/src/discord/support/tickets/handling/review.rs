//! « Accept » and « Refuse », under a request for a ticket.
// Bot: ticketService.ts, `handleTicketButton`, actions `approve` and `reject`.
use runique::{prelude::tracing, translation::Lang};

use super::{actor, for_staff, ticket_of_form};
use crate::{
    answers::{tell, tell_text},
    ticket_here::TicketHere,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, TextField},
    sending::calls::{ComponentCall, FormCall},
};
use entities_support::ticket::{Model, TicketStatus};
use guild_tickets::cycle::{NotDone, finding::home_of, reviews::review};

const REASON: &str = "reason";
const LONGEST_REASON: u16 = 500;

const ALREADY_HANDLED: &str = "y3_ticket_already_handled";

pub async fn approve(call: &ComponentCall) -> Result<(), Failed> {
    let Some(ticket) = pending(call, "y3_ticket_approve_staff_only").await? else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let home = home_of(&ticket).to_string();
    let told = match review::approve(&call.engine, &home, ticket, &actor(call)).await {
        Ok(approved) if approved.ticket.is_some() => {
            let message = [("message", approved.told.as_str())];
            said_with(call.lang, "y3_ticket_approved_reply", &message)
        }
        Ok(approved) => approved.told,
        Err(why) => refusal(why, call.lang),
    };
    tell(call, told).await
}

/// Asks why the request is refused.
pub async fn ask_why(call: &ComponentCall) -> Result<(), Failed> {
    let Some(ticket) = pending(call, "y3_ticket_reject_staff_only").await? else {
        return Ok(());
    };
    let told = |name: &str| said(call.lang, &format!("y3_ticket_reject_modal_{name}"));
    let name = format!("modal:ticket:reject:{}", ticket.id);
    let reason = TextField::paragraph(REASON)
        .optional()
        .hint(told("ph"))
        .at_most(LONGEST_REASON);
    let form = Form::new(name, told("title")).with(told("label"), reason);
    call.open_form(&form).await
}

pub async fn reject(call: &FormCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let unknown = "y3_ticket_request_not_found";
    let Some(here) = TicketHere::named(call, ticket_of_form(call), unknown).await? else {
        return Ok(());
    };
    let ticket = here.ticket;
    if ticket.status != TicketStatus::Pending {
        return tell_text(call, ALREADY_HANDLED).await;
    }
    let reason = call.text(REASON).map(str::trim);
    let reason = reason.filter(|reason| !reason.is_empty());
    let home = home_of(&ticket).to_string();
    let told = match review::reject(&call.engine, &home, ticket, &actor(call), reason).await {
        Ok(()) => said(call.lang, "y3_ticket_rejected_reply"),
        Err(why) => refusal(why, call.lang),
    };
    tell(call, told).await
}

/// The request, for who handles it and while nobody dealt with it; the others are told.
async fn pending(call: &ComponentCall, refused: &str) -> Result<Option<Model>, Failed> {
    let Some(here) = for_staff(call, refused).await? else {
        return Ok(None);
    };
    if here.ticket.status != TicketStatus::Pending {
        tell_text(call, ALREADY_HANDLED).await?;
        return Ok(None);
    }
    Ok(Some(here.ticket))
}

/// What the staff is told of a decision that didn't go through.
// Bot: `approvalErrorMessage`.
fn refusal(why: NotDone, lang: Lang) -> String {
    match why {
        NotDone::Refused(why) => why,
        NotDone::Failed(why) => {
            tracing::error!(why, "demande de ticket non traitée");
            said(lang, "y3_ticket_create_failed_config")
        }
    }
}
