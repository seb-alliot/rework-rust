//! What the ticket says of its own steps: locked, taken, closed.
use runique::{prelude::tracing, translation::Lang};

use crate::{
    cycle::{
        Actor,
        channel::ticket_channel::{messages_of_bot, post},
        embed, said, said_with,
        staff_work::buttons::closed_buttons,
    },
    records::journal,
};
use base_discord::requests::messages::{self, Embed, Mentions, Message, Posted};
use entities_support::ticket::Model;

/// What tells that nobody writes in the ticket yet.
// Bot: ticketService.ts, `buildTicketLockNoticeEmbed`.
pub(in crate::cycle) fn lock_notice(staff: Option<&str>, lang: &Lang) -> Message {
    let staff = staff.map_or_else(String::new, |staff| format!(" ({staff})"));
    let description = said_with(lang, "y3_ticket_lock_notice_desc", &[("staff", &staff)]);
    let title = said(lang, "y3_ticket_lock_notice_title");
    Message::embed(embed(title, description, journal::WARNING))
}

/// Tells who took the ticket, and calls who it was `given_to` by someone else.
// Bot: ticketService.ts, `announceTicketClaim`.
pub async fn announce_claim(channel_id: &str, claimed: Embed, given_to: Option<&str>) {
    let mut told = Message::embed(claimed);
    let Some(user_id) = given_to else {
        tell_claim(channel_id, &told).await;
        return;
    };
    let named = format!("<@{user_id}>");
    told.mentions = Mentions::of_member(user_id);
    if write_over_lock(channel_id, &told).await {
        // A message written over notifies nobody.
        let call = Message::text(named).notifying(told.mentions);
        post(channel_id, &call).await;
    } else {
        told.content = Some(named);
        post(channel_id, &told).await;
    }
}

/// Tells who took the ticket, in place of the notice that it was locked when it is still
/// there.
pub(in crate::cycle) async fn tell_claim(channel_id: &str, claimed: &Message) {
    if !write_over_lock(channel_id, claimed).await {
        post(channel_id, claimed).await;
    }
}

/// Writes `claimed` over the notice that the ticket was locked; whether it was still there.
async fn write_over_lock(channel_id: &str, claimed: &Message) -> bool {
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
    if let Some(notice) = posted.iter().find(|message| is_notice(message)) {
        match messages::edit(channel_id, &notice.id, claimed).await {
            Ok(()) => return true,
            Err(error) => tracing::warn!(%error, "avis de verrou non remplacé"),
        }
    }
    false
}

/// Tells in the ticket that it was closed, with what the staff may do next.
pub(in crate::cycle) async fn tell_closed(
    channel_id: &str,
    ticket: &Model,
    lang: &Lang,
    by: &Actor<'_>,
) {
    let description = said_with(lang, "y3_ticket_close_embed_desc", &[("id", by.id)]);
    let title = said(lang, "y3_ticket_log_closed_title");
    let message = Message::embed(embed(title, description, journal::DANGER))
        .with_components(vec![closed_buttons(ticket, lang)])
        .notifying(Mentions::of_member(by.id));
    post(channel_id, &message).await;
}
