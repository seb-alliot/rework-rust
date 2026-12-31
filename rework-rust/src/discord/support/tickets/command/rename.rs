//! `/ticket rename`: for the staff, and for who opened the ticket.
use super::told_of;
use crate::{
    answers::{tell, tell_text},
    handling::actor,
    ticket_here::TicketHere,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use guild_tickets::cycle::channel::renaming;

pub async fn rename(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !here.is_opener(call) && !here.is_staff(call) {
        return tell_text(call, "c7_ticket_rename_err_no_permission").await;
    }
    call.answer_later_privately().await?;
    let asked = call.text("nom").unwrap_or_default();
    let why = match renaming::rename(&call.engine, &here.ticket, &actor(call), asked).await {
        Ok(Some(name)) => {
            let name = [("name", name.as_str())];
            return tell(
                call,
                said_with(call.lang, "c7_ticket_rename_success", &name),
            )
            .await;
        }
        Ok(None) => said(call.lang, "y3_ticket_rename_missing_channel"),
        Err(why) => told_of(why).unwrap_or_else(|| said(call.lang, "c7_ticket_unknown_error")),
    };
    let why = [("error", why.as_str())];
    tell(
        call,
        said_with(call.lang, "c7_ticket_rename_err_failed", &why),
    )
    .await
}
