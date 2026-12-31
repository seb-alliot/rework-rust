//! `/ticket summarize`, `/ticket draft` and `/ticket translate`. What comes back is private
//! and mentions nobody: the staff reads it again before posting anything.
use super::{Task, Written, translation, write};
use crate::{
    answers,
    outside::{begin, tell_why},
    ticket_here::TicketHere,
};
use base_writing::sent_values::{cut_text, length};
use discord_shared::{
    checks::failures::Failed,
    language::said,
    sending::calls::{Call, CommandCall},
};

/// A little under what Discord takes in a message, in UTF-16 units.
const LONGEST: usize = 1990;

pub async fn summarize(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    answer(call, here, Task::Summarize, "tkai_summary_header").await
}

pub async fn draft(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    answer(call, here, Task::Draft, "tkai_draft_header").await
}

pub async fn translate(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    let to = call.text("langue").unwrap_or_default();
    match translation::translate(call, here, call.text("texte"), to).await {
        Ok(translated) => show(call, &translated.header, &translated.text, "").await,
        Err(failure) => tell_why(call, failure.said()).await,
    }
}

async fn answer(call: &Call, here: &TicketHere, task: Task, header: &str) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    let Written { text, is_of_end } = match write(call, here, task).await {
        Ok(written) => written,
        Err(failure) => return tell_why(call, failure.said()).await,
    };
    let note = if is_of_end {
        format!("\n-# {}", said(call.lang, "tkai_truncated"))
    } else {
        String::new()
    };
    show(call, &said(call.lang, header), &text, &note).await
}

/// The text under its header, cut so that the note fits too.
async fn show(call: &Call, header: &str, text: &str, note: &str) -> Result<(), Failed> {
    let room = LONGEST.saturating_sub(length(header) + length(note));
    let text = cut_text(text, room);
    answers::tell(call, format!("{header}\n{text}{note}")).await
}
