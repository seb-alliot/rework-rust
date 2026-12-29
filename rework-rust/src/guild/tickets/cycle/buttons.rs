//! The buttons the staff has under a ticket: the bot answers them.
use runique::translation::Lang;

use super::said;
use base_database::db::now;
use base_discord::requests::messages::components::{Button, Component, Style};
use entities_support::ticket::{Model, TicketStatus};

/// Whether the ticket is kept from deletion now: a lock that ended counts no more.
// Bot: ticketLifecycleService.ts, `resolveDeletionLock`.
pub(crate) fn is_kept(ticket: &Model) -> bool {
    ticket.deletion_locked
        && ticket
            .deletion_locked_until
            .is_none_or(|until| until > now())
}

/// The buttons the staff has under a closed ticket. Deleting stays there, off,
/// under a lock.
// Bot: ticketService.ts, `buildClosedTicketButtons`.
pub(crate) fn closed_buttons(ticket: &Model, lang: &Lang) -> Component {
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

/// The buttons the staff has under an open ticket, the first one named `claim`; it is
/// missing from a ticket that can't be taken over.
pub(crate) fn staff_buttons(ticket_id: &str, lang: &Lang, claim: Option<&str>) -> Component {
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
