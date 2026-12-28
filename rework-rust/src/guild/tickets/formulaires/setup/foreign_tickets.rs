//! What is sent to take over the tickets another bot left. The bot reads the channels
//! and does the rest: each form only says what it takes.
use form_shared::page_form::{Field, Sent::*};

/// `categoryIds`: none for the channels the bot recognises by itself. `offset`: where
/// it goes on from.
pub const SEARCH: &[Field] = &[("categoryIds", Several), ("offset", Number)];

/// `categoryIds`: those of the search that found the channels.
pub const TAKEN: &[Field] = &[
    ("channelIds", Several),
    ("categoryIds", Several),
    ("postPanel", Toggle),
    ("transcripts", Toggle),
];

form_shared::page_form!(
    /// Where the tickets of another bot are looked for.
    ForeignTicketSearch,
    "foreign_ticket_search",
    SEARCH
);

form_shared::page_form!(
    /// Those the server keeps.
    ForeignTickets,
    "foreign_tickets",
    TAKEN
);
