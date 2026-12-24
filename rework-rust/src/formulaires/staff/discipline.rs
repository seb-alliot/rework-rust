//! `/dashboard/{guild_id}/staff-management`: the warnings of the staff, its blacklist
//! and what they lead to. The times go as they are written, on the server's clock.

use crate::formulaires::shared::page_form::{
    Sent::{Number, Toggle, Words, WordsOrNull},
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

page_form!(
    /// `POST …/discipline`: `guild::staff::settings::change`.
    DisciplineSettings,
    "staff_discipline",
    &[
        ("actionMode", Words),
        ("warnsToDemote", Number),
        ("warnsToBlacklist", Number),
        ("demoteRemoveAllRoles", Toggle),
        ("blacklistPermanentByDefault", Toggle),
    ],
);
