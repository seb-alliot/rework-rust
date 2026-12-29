//! What the ticket says of its own steps: locked, taken, closed.
use runique::{prelude::tracing, translation::Lang};

use super::{
    Actor,
    buttons::closed_buttons,
    embed, said, said_with,
    ticket_channel::{messages_of_bot, post},
};
use crate::records::journal;
use base_discord::requests::messages::{self, Embed, Mentions, Message, Posted};
use entities_support::ticket::Model;

/// What tells that nobody writes in the ticket yet.
// Bot: ticketService.ts, `buildTicketLockNoticeEmbed`.
pub(super) fn lock_notice(staff: Option<&str>, lang: &Lang) -> Message {
    let staff = staff.map_or_else(String::new, |staff| format!(" ({staff})"));
    let description = said_with(lang, "y3_ticket_lock_notice_desc", &[("staff", &staff)]);
    let title = said(lang, "y3_ticket_lock_notice_title");
    Message::embed(embed(title, description, journal::WARNING))
}

/// Tells who took the ticket, in place of the notice that it was locked when it
/// is still there. It mentions who it was `given_to` by someone else.
// Bot: ticketService.ts, `announceTicketClaim`.
pub(crate) async fn announce_claim(channel_id: &str, claimed: Embed, given_to: Option<&str>) {
    let titles = ["fr", "en"].map(|lang| said(&Lang::from(lang), "y3_ticket_lock_notice_title"));
    let is_notice = |message: &Posted| {
        let texts = message
            .components
            .iter()
            .flat_map(|part| part["components"].as_array().into_iter().flatten());
        let mut texts = texts.filter_map(|part| part["content"].as_str());
        texts.any(|text| titles.iter().any(|title| text.contains(title)))
            || message.embeds.iter().any(|embed| {
                titles
                    .iter()
                    .any(|title| embed["title"].as_str() == Some(title))
            })
    };
    let posted = messages_of_bot(channel_id, 50).await;
    let mut claimed = Message::embed(claimed);
    if let Some(user_id) = given_to {
        claimed.content = Some(format!("<@{user_id}>"));
        claimed.mentions = Mentions::of_member(user_id);
    }
    if let Some(notice) = posted.iter().find(|message| is_notice(message)) {
        match messages::edit(channel_id, &notice.id, &claimed).await {
            Ok(()) => return,
            Err(error) => tracing::warn!(%error, "avis de verrou non remplacé"),
        }
    }
    post(channel_id, &claimed).await;
}

/// Tells in the ticket that it was closed, with what the staff may do next.
pub(super) async fn tell_closed(channel_id: &str, ticket: &Model, lang: &Lang, by: &Actor<'_>) {
    let description = said_with(lang, "y3_ticket_close_embed_desc", &[("id", by.id)]);
    let title = said(lang, "y3_ticket_log_closed_title");
    let message = Message::embed(embed(title, description, journal::DANGER))
        .with_components(vec![closed_buttons(ticket, lang)])
        .notifying(Mentions::of_member(by.id));
    post(channel_id, &message).await;
}
