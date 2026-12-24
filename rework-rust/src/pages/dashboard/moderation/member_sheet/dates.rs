//! The dates as the sheet writes them.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// A date the bot doesn't have.
pub const NONE: &str = "—";

/// `Aujourd'hui`, `Hier`, then `Il y a 5 jours`.
pub fn days_ago(date: Option<&DateTime<Utc>>) -> String {
    let Some(date) = date else {
        return NONE.to_string();
    };
    match (Utc::now() - date).num_days() {
        ..=0 => text("mp_today"),
        1 => text("mp_yesterday"),
        days => text_with("mp_days_ago", &[("count", &days.to_string())]),
    }
}
