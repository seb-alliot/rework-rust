//! What may be done to the member.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The dialog of the four sanctions, as `member_case.js` fills it.
#[derive(Serialize)]
pub struct Action {
    /// What the bot calls it; `segmented` picks it.
    value: &'static str,
    label: String,
    icon: &'static str,
    /// Of its button.
    is_danger: bool,
    /// The title of the dialog.
    asks: String,
    /// `{reason}` and `{duration}` are written by the script.
    about: String,
}

impl Action {
    pub fn all(name: &str) -> Vec<Self> {
        [
            (
                "WARN",
                "mcm_action_warn",
                "alert-triangle",
                ("mcm_confirm_warn_title", "mcm_confirm_warn_desc"),
            ),
            (
                "TIMEOUT",
                "mcm_action_exclude",
                "clock",
                ("mcm_confirm_timeout_title", "mcm_confirm_timeout_desc"),
            ),
            (
                "KICK",
                "mcm_action_kick",
                "log-out",
                ("mcm_confirm_kick_title", "mcm_confirm_kick_desc"),
            ),
            (
                "BAN",
                "mcm_action_ban",
                "gavel",
                ("mcm_confirm_ban_title", "mcm_confirm_ban_desc"),
            ),
        ]
        .into_iter()
        .map(|(value, label, icon, (asks, about))| Self {
            value,
            label: text(label),
            icon,
            is_danger: matches!(value, "KICK" | "BAN"),
            asks: text_with(asks, &[("name", name)]),
            about: text(about),
        })
        .collect()
    }
}
