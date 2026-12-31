//! What one of the staff signs with, and under which name their answers go.
// Bot: ticketService.ts, `handleTicketButton`, actions `signature` and `sendas`.
use super::{for_staff, staff_panel, ticket_of_button, ticket_of_form};
use crate::{
    answers::{UNKNOWN_TO_FORM, tell},
    ticket_here::TicketHere,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, TextField},
    sending::calls::{ComponentCall, FormCall},
};
use guild_tickets::{formulaires::Signature, setup::signature};

const SIGNATURE: &str = "signature";
const LONGEST: u16 = 1000;

const STAFF_ONLY: &str = "y3_ticket_panel_staff_only";

/// Sends their answers under the other name: theirs, or the bot's.
pub async fn send_as_other(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, STAFF_ONLY).await? else {
        return Ok(());
    };
    let (db, data_id) = (&call.engine.db, here.ticket.guild_id.as_str());
    let (_, is_sent_as_me) = signature::of_member(db, data_id, &call.user_id).await?;
    signature::send_as_me(db, data_id, &call.user_id, !is_sent_as_me).await?;
    call.update(staff_panel::drawn(call, &here.ticket).await?)
        .await
}

pub async fn ask(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, STAFF_ONLY).await? else {
        return Ok(());
    };
    let db = &call.engine.db;
    let (signed, _) = signature::of_member(db, &here.ticket.guild_id, &call.user_id).await?;
    // The names it shows in braces are those a signature may hold.
    let mut field = TextField::paragraph(SIGNATURE)
        .optional()
        .at_most(LONGEST)
        .hint(said(call.lang, "y3_ticket_signature_ph"));
    if !signed.is_empty() {
        field = field.holding(signed);
    }
    // Bot: the form didn't name the ticket, and the signature was kept under the server
    // it was sent from: on the one of the staff, no ticket ever read it.
    let form = Form::new(
        format!("modal:ticket:signature:{}", ticket_of_button(call)),
        said(call.lang, "y3_ticket_signature_modal_title"),
    )
    .with(said(call.lang, "y3_ticket_signature_modal_label"), field);
    call.open_form(&form).await
}

pub async fn keep(call: &FormCall) -> Result<(), Failed> {
    let here = TicketHere::named(call, ticket_of_form(call), UNKNOWN_TO_FORM).await?;
    let Some(here) = here else {
        return Ok(());
    };
    let content = Signature::kept(call.text(SIGNATURE).unwrap_or_default().trim());
    let db = &call.engine.db;
    signature::sign_with(db, &here.ticket.guild_id, &call.user_id, content).await?;
    let told = if content.is_empty() {
        said(call.lang, "y3_ticket_signature_deleted")
    } else {
        let content = [("content", content)];
        said_with(call.lang, "y3_ticket_signature_saved", &content)
    };
    tell(call, told).await
}
