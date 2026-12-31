//! What a ticket asks outside of Discord: a model, the articles of the server, GitHub.
pub mod ai;
pub mod answer_buttons;
pub mod articles;
pub mod first_answer;
pub mod github;

use crate::{answers, ticket_here::TicketHere};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::Call};

/// Has the staff wait for an answer only they see; `false` once told that the ticket isn't
/// theirs to handle.
pub(crate) async fn begin(call: &Call, here: &TicketHere) -> Result<bool, Failed> {
    if !here.is_staff(call) {
        answers::tell_text(call, "c7_ticket_access_err_staff_only").await?;
        return Ok(false);
    }
    call.answer_later_privately().await?;
    Ok(true)
}

/// Says why it wasn't done, `None` for what only the logs know.
pub(crate) async fn tell_why(call: &Call, why: Option<String>) -> Result<(), Failed> {
    let why = why.unwrap_or_else(|| said(call.lang, "c7_ticket_unknown_error"));
    answers::tell(call, format!("❌ {why}")).await
}
