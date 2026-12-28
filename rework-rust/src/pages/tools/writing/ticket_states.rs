//! The state of a ticket, as the pages of who asked name it.
use super::translated_texts::text;

/// `state`: what the bot names it, shown as it is when it has no text.
pub fn ticket_state(state: String) -> String {
    match state.as_str() {
        "OPEN" => text("e1_tickets_status_open"),
        "PENDING" => text("e1_tickets_status_pending"),
        "QUEUED" => text("e1_tickets_status_queued"),
        "CLAIMED" => text("e1_tickets_status_claimed"),
        "CLOSED" => text("e1_tickets_status_closed"),
        "REJECTED" => text("e1_tickets_status_rejected"),
        "ARCHIVED" => text("e1_tickets_status_archived"),
        "ORPHANED" => text("e1_tickets_status_orphaned"),
        _ => state,
    }
}
