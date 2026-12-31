//! The name of a ticket's channel, which starts with the state of the ticket.
// Bot: ticketLifecycleService.ts, `archivedChannelName` and `activeChannelName`.
use crate::cycle::channel::ticket_channel::cut;

/// In both languages: the closing writes the one of the server.
// Bot: `closed-` was missing, and an archived channel was named `archive-closed-`.
const STATES: [&str; 5] = ["ticket-", "fermé-", "fermer-", "closed-", "archive-"];

/// The name `current` in another state.
pub(in crate::cycle) fn name_for(state: &str, current: &str) -> String {
    let base = STATES.iter().find_map(|state| current.strip_prefix(state));
    cut(format!("{state}{}", base.unwrap_or(current)))
}
