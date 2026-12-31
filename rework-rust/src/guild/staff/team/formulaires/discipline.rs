//! `/dashboard/{guild_id}/staff-management`: the warnings of the staff and its blacklist. The times go as they are written, on the server's clock.

use form_shared::page_form::{
    Sent::{Words, WordsOrNull},
    page_form,
};

page_form!(
    /// `POST …/new/warning`, which the bot writes.
    NewWarning,
    "staff_warning",
    &[
        ("staffUserId", Words),
        ("reason", Words),
        ("expiresAt", WordsOrNull),
    ],
);

page_form!(
    /// `POST …/new/blacklisted`, which the bot writes.
    NewBlacklisted,
    "staff_blacklisted",
    &[
        ("staffUserId", Words),
        ("reason", Words),
        ("endDate", WordsOrNull),
    ],
);
