//! `PUT /api/admin/support-server`: Kotbo's own server, its channel of states and the
//! roles it gives. The bot's route (`admin.ts`).
use form_shared::page_form::{Sent, page_form};

page_form!(
    /// The page tells the ids pasted apart.
    SupportServer,
    "support_server",
    &[
        ("guildId", Sent::WordsOrNull),
        ("statusChannelId", Sent::WordsOrNull),
        ("betaRoleId", Sent::WordsOrNull),
        ("betaUserIds", Sent::Words),
        ("premiumRoleId", Sent::WordsOrNull),
        ("premiumUserIds", Sent::Words),
    ],
);
