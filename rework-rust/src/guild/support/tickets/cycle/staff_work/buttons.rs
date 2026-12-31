//! The buttons the staff has under a ticket: the bot answers them.
use runique::{
    prelude::{
        serde_json::{Value, json},
        tracing,
    },
    translation::Lang,
};

use crate::cycle::{
    channel::{ticket_channel::messages_of_bot, welcome::IS_CONTAINERS},
    said,
};
use base_database::db::now;
use base_discord::requests::messages::{
    self,
    components::{Button, Component, Style},
};
use entities_support::ticket::{Model, TicketStatus};

/// Whether the ticket is kept from deletion now: a lock that ended counts no more.
// Bot: ticketLifecycleService.ts, `resolveDeletionLock`.
pub fn is_kept(ticket: &Model) -> bool {
    ticket.deletion_locked
        && ticket
            .deletion_locked_until
            .is_none_or(|until| until > now())
}

/// The buttons the staff has under a closed ticket. Deleting stays there, off,
/// under a lock.
// Bot: ticketService.ts, `buildClosedTicketButtons`.
pub fn closed_buttons(ticket: &Model, lang: &Lang) -> Component {
    let is_kept = is_kept(ticket);
    let button = |action: &str, style: Style, emoji: &str| {
        let label = said(lang, &format!("y3_ticket_btn_{action}"));
        Button::new(style, format!("ticket:{action}:{}", ticket.id), label).with_emoji(emoji)
    };
    Component::buttons(vec![
        button("reopen", Style::Success, "🔓"),
        if ticket.status == TicketStatus::Archived {
            button("unarchive", Style::Primary, "📤")
        } else {
            button("archive", Style::Secondary, "📦")
        },
        if is_kept {
            button("unlock", Style::Secondary, "🔓")
        } else {
            button("lock", Style::Secondary, "🔐")
        },
        button("delete", Style::Danger, "🗑️").disabled(is_kept),
    ])
}

/// Draws the buttons under the closed ticket again, once it is locked or not any more.
// Bot: ticketService.ts, `refreshClosedTicketButtons`.
pub async fn refresh_closed(channel_id: &str, ticket: &Model, lang: &Lang) {
    let delete = format!("ticket:delete:{}", ticket.id);
    let is_row = |part: &Value| {
        let mut buttons = part["components"].as_array().into_iter().flatten();
        buttons.any(|button| button["custom_id"] == delete.as_str())
    };
    let posted = messages_of_bot(channel_id, 30).await;
    let mut posted = posted.into_iter();
    let Some(mut message) = posted.find(|message| message.components.iter().any(is_row)) else {
        return;
    };
    for row in message.components.iter_mut().filter(|part| is_row(part)) {
        *row = json!(closed_buttons(ticket, lang));
    }
    let mut written = json!({ "components": message.components });
    if message.is_containers() {
        written["flags"] = json!(IS_CONTAINERS);
    }
    if let Err(refusal) = messages::edit_written(channel_id, &message.id, written).await {
        tracing::warn!(
            why = refusal.in_full(),
            "boutons du ticket fermé non mis à jour"
        );
    }
}

/// The buttons the staff has under an open ticket, the first one named `claim`; it is
/// missing from a ticket that can't be taken over.
pub fn staff_buttons(ticket_id: &str, lang: &Lang, claim: Option<&str>) -> Component {
    let button = |action: &str, label: &str, style: Style, emoji: &str| {
        let label = said(lang, &format!("y3_ticket_btn_{label}"));
        Button::new(style, format!("ticket:{action}:{ticket_id}"), label).with_emoji(emoji)
    };
    let claim = claim.map(|label| button("claim", label, Style::Primary, "🛠️"));
    let mut buttons: Vec<Button> = claim.into_iter().collect();
    buttons.extend([
        button("info", "member_info", Style::Secondary, "🔍"),
        button("macros", "macros", Style::Secondary, "⚡"),
        button("close", "close", Style::Danger, "🔒"),
    ]);
    Component::buttons(buttons)
}
