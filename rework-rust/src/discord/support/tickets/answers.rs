//! What several steps answer in the same words.
use runique::translation::Lang;

use base_discord::requests::messages::Message;
use base_writing::sent_values::Filled;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::Call,
};
use entities_support::ticket_blacklist as kept_out;

/// The names of the texts for a ticket that isn't there: under a button, in a form, and for
/// `/ticket`.
pub const UNKNOWN_TO_BUTTON: &str = "y3_ticket_not_found_db";
pub const UNKNOWN_TO_FORM: &str = "y3_ticket_not_found";
pub const UNKNOWN_TO_COMMAND: &str = "c7_ticket_err_no_ticket";

/// Tells only who asked: in place of what they were told to wait for, else at once.
pub async fn tell(call: &Call, told: impl Into<String>) -> Result<(), Failed> {
    let told = Message::text(told.into());
    if call.has_begun() {
        call.edit_answer(&told).await
    } else {
        call.answer_privately(&told).await
    }
}

/// [`tell`], with the text of the bot under `name`.
pub async fn tell_text(call: &Call, name: &str) -> Result<(), Failed> {
    tell(call, said(call.lang, name)).await
}

/// What a member kept out of the tickets is told.
// Bot: ticketService.ts, `ticketBlacklistMessage`.
pub fn kept_out(entry: &kept_out::Model, lang: Lang) -> String {
    let mut told = said(lang, "y3_ticket_blacklisted");
    if let Some(reason) = entry.reason.filled() {
        let reason = [("reason", reason)];
        told.push('\n');
        told.push_str(&said_with(lang, "y3_ticket_blacklist_reason", &reason));
    }
    if let Some(end) = entry.expires_at {
        let end = end.and_utc().timestamp().to_string();
        told.push('\n');
        told.push_str(&said_with(
            lang,
            "y3_ticket_blacklist_until",
            &[("ts", &end)],
        ));
    }
    told
}
