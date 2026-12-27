//! What the tickets of a server are connected to. The bot seals the keys and saves
//! them: each form only says what it reads.
use form_shared::page_form::{Field, Sent::*};

pub const API_KEY: &[Field] = &[("apiKey", Words)];

/// `labels` is separated by commas in the page, a list for the bot.
pub const REPOSITORY: &[Field] = &[("repo", Words), ("token", Words), ("labels", Words)];

pub const STORAGE: &[Field] = &[
    ("enabled", Toggle),
    ("endpoint", Words),
    ("region", Words),
    ("bucket", Words),
    ("prefix", Words),
    ("accessKeyId", Words),
    ("secretAccessKey", Words),
];

form_shared::page_form!(
    /// The key of AI of the server.
    TicketAiKey,
    "ticket_ai_key",
    API_KEY
);

form_shared::page_form!(
    /// Where the staff makes an issue of a ticket.
    TicketRepository,
    "ticket_repository",
    REPOSITORY
);

form_shared::page_form!(
    /// Where the transcripts are copied.
    TicketStorage,
    "ticket_storage",
    STORAGE
);
