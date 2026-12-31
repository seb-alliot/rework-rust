//! `/ticket issue`: the staff writes the title and the summary, nothing is copied from the
//! ticket.
use runique::prelude::tracing;

use crate::{
    answers,
    outside::{begin, tell_why},
    ticket_here::TicketHere,
};
use discord_shared::{checks::failures::Failed, language::said_with, sending::calls::CommandCall};
use guild_tickets::{cycle::NotDone, outside_discord::github::create_issue};

pub async fn issue(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    let title = call.text("titre").unwrap_or_default();
    let summary = call.text("resume").unwrap_or_default();
    let created = create_issue(&call.engine.db, &here.ticket, title, summary, call.lang).await;
    match created {
        Ok(issue) => {
            let number = issue.number.to_string();
            let values = [("number", number.as_str()), ("url", issue.url.as_str())];
            answers::tell(call, said_with(call.lang, "tkg_created", &values)).await
        }
        Err(NotDone::Refused(why)) => tell_why(call, Some(why)).await,
        Err(NotDone::Failed(why)) => {
            tracing::error!(ticket_id = %here.ticket.id, why, "issue GitHub non créée");
            tell_why(call, None).await
        }
    }
}
