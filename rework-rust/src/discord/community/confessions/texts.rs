//! What the member is told of what they did.
use runique::translation::Lang;

use super::in_seconds;
use base_discord::requests::messages::Message;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::Call,
};
use guild_confessions::posts::{Author, LONGEST_TEXT, NotSent, Removal};

/// What is shown of a text whose author is read, in UTF-16 units.
const LONGEST_QUOTE: usize = 500;

/// Answers with one text, for who asked alone.
pub async fn tell(call: &Call, name: &str) -> Result<(), Failed> {
    let text = Message::text(said(call.lang, name));
    call.answer_privately(&text).await
}

/// The same once the answer was promised.
pub async fn tell_later(call: &Call, name: &str) -> Result<(), Failed> {
    call.edit_answer(&Message::text(said(call.lang, name)))
        .await
}

/// Why it wasn't sent, with the text of the member: the form they wrote it in is gone.
pub fn not_sent(lang: Lang, why: NotSent, text: &str) -> Message {
    let told = match why {
        NotSent::TooSoon(seconds) => {
            let when = in_seconds(seconds);
            said_with(lang, "conf_err_cooldown", &[("when", &when)])
        }
        NotSent::TooLong => {
            let most = LONGEST_TEXT.to_string();
            said_with(lang, "conf_err_too_long", &[("max", &most)])
        }
        NotSent::Empty => said(lang, "conf_err_empty"),
        NotSent::Mention => said(lang, "conf_err_mention"),
        NotSent::Blocked => said(lang, "conf_err_blocked"),
        NotSent::NotConfigured => said(lang, "conf_err_not_configured"),
        NotSent::NoReview => said(lang, "conf_err_review_unavailable"),
        NotSent::Failed => said(lang, "conf_err_send_failed"),
        NotSent::Closed => said(lang, "conf_err_closed"),
    };
    if why == NotSent::Blocked || text.trim().is_empty() {
        return Message::text(told);
    }
    Message::text(format!("{told}\n\n{}\n{text}", said(lang, "conf_draft")))
}

pub fn removal(outcome: &Removal) -> &'static str {
    match outcome {
        Removal::Done => "conf_removed",
        Removal::MessageKept => "conf_removed_message_kept",
        Removal::NotFound => "conf_err_not_found",
        Removal::Already => "conf_err_already_removed",
    }
}

/// Who wrote it, with the start of the text quoted.
pub fn revealed(lang: Lang, author: &Author) -> String {
    let content = cut_text(&author.content, LONGEST_QUOTE).replace('\n', "\n> ");
    let author = format!("<@{}>", author.user_id);
    let values = [("author", author.as_str()), ("content", content.as_str())];
    said_with(lang, "conf_revealed", &values)
}
