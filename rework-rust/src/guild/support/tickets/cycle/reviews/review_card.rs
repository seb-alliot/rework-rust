//! What the staff reads of a request for a ticket, in the channel of the reviews.
// Bot: ticketService.ts, `buildTicketReviewEmbed` and `updateTicketReviewCard`.
use runique::translation::Lang;

use crate::{
    cycle::{
        Actor,
        channel::ticket_channel,
        embed, said, said_with,
        staff_work::roles::{TicketRoles, mentions},
    },
    records::journal::{self, message_footer},
    setup::settings::TicketSettings,
};
use base_discord::requests::messages::{
    self, Embed, Mentions, Message,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;
use entities_support::ticket::Model;

const LONGEST_FIELD: usize = 1024;

pub(in crate::cycle) enum Decision<'a> {
    Accepted,
    /// With its reason, when the staff gave one.
    Refused(Option<&'a str>),
}

/// The request, with what to answer it: it mentions the team of its type.
pub(in crate::cycle) fn pending(
    ticket: &Model,
    settings: &TicketSettings,
    required: usize,
    lang: &Lang,
) -> Message {
    let type_id = ticket.ticket_type_id.as_deref();
    let ping = TicketRoles::of(settings, type_id, None).ping;
    let mut told = request(ticket, lang);
    // A single approval needs no count.
    if required > 1 {
        let by = ticket.approved_by.as_deref().unwrap_or_default();
        let (count, required) = (by.len().to_string(), required.to_string());
        let values = [("count", count.as_str()), ("required", &required)];
        let title = said_with(lang, "tka_review_progress_title", &values);
        let by: Vec<String> = by.iter().map(|id| format!("<@{id}>")).collect();
        told.fields.push((title, or_dash(&by.join(", ")), false));
    }
    let button = |action: &str, label: &str, style: Style, emoji: &str| {
        let label = said(lang, &format!("y3_ticket_btn_{label}"));
        Button::new(style, format!("ticket:{action}:{}", ticket.id), label).with_emoji(emoji)
    };
    let buttons = Component::buttons(vec![
        button("approve", "approve", Style::Success, "✅"),
        button("reject", "reject", Style::Danger, "⛔"),
        button("info", "member_info", Style::Secondary, "🔍"),
        button("macros", "macros", Style::Secondary, "⚡"),
    ]);
    Message {
        content: mentions(&ping),
        mentions: Mentions::Only {
            users: Vec::new(),
            roles: ping,
        },
        ..Message::embed(told).with_components(vec![buttons])
    }
}

/// Shows who accepted so far, notifying nobody again.
pub(in crate::cycle) async fn show_progress(
    ticket: &Model,
    settings: &TicketSettings,
    required: usize,
    lang: &Lang,
) {
    let message = Message {
        mentions: Mentions::Closed,
        ..pending(ticket, settings, required, lang)
    };
    write_over(ticket, &message).await;
}

/// Shows the decision, without buttons: nobody deals with the request again.
pub(in crate::cycle) async fn decide(
    ticket: &Model,
    decision: Decision<'_>,
    reviewer: &Actor<'_>,
    lang: &Lang,
) {
    let (state, color, reason) = match decision {
        Decision::Accepted => ("approved", journal::SUCCESS, None),
        Decision::Refused(reason) => ("rejected", journal::DANGER, reason),
    };
    let told = |key: &str| said(lang, &format!("y3_ticket_card_{key}"));
    let mut fields = request(ticket, lang).fields;
    let by = format!("<@{}>", reviewer.id);
    fields.push((told(&format!("{state}_by")), by, true));
    if let Some(reason) = reason {
        let reason = cut_text(reason, LONGEST_FIELD).to_string();
        fields.push((told("motive"), reason, false));
    }
    let decided = Embed {
        title: told(&format!("{state}_title")),
        color,
        fields,
        ..request(ticket, lang)
    };
    let message = Message::embed(decided).with_components(Vec::new());
    write_over(ticket, &message).await;
}

async fn write_over(ticket: &Model, message: &Message) {
    let place = (&ticket.review_channel_id, &ticket.review_message_id);
    if let (Some(channel_id), Some(message_id)) = place {
        let written = messages::edit(channel_id, message_id, message).await;
        ticket_channel::log_failure(written, "carte de validation");
    }
}

fn request(ticket: &Model, lang: &Lang) -> Embed {
    let told = |key: &str| said(lang, &format!("y3_ticket_{key}"));
    let who = [("id", ticket.user_id.as_str()), ("user", &ticket.username)];
    let label = ticket.ticket_type_label.clone();
    let label = label.filter(|label| !label.is_empty());
    let short = |text: &str| or_dash(cut_text(text, LONGEST_FIELD));
    Embed {
        fields: vec![
            (
                told("f_type"),
                label.unwrap_or_else(|| told("standard_ticket")),
                true,
            ),
            (told("f_reason"), short(&ticket.reason), true),
            (told("f_description"), short(&ticket.description), false),
        ],
        footer: Some(message_footer(&ticket.id)),
        ..embed(
            told("card_pending_title"),
            said_with(lang, "y3_ticket_card_pending_desc", &who),
            journal::WARNING,
        )
    }
}

fn or_dash(text: &str) -> String {
    let text = if text.is_empty() { "-" } else { text };
    text.to_string()
}
