//! What can't be undone: starting over from the first season, and taking back
//! the last closing of a season.
use runique::prelude::*;

use super::{Asked, answer::Overview};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub struct DangerZone {
    /// Where to close a season without losing the clans.
    rather: String,
    starts_over: Asked,
    /// What taking back the last closing does, in two paragraphs.
    back_to: String,
    restores: String,
    takes_back: Asked,
    /// The first season has no closing to take back.
    has_closing: bool,
}

pub fn load(overview: &Overview) -> DangerZone {
    let season = overview.current_clan_season;
    let current = season.to_string();
    let before = (season - 1).to_string();
    let two_before = (season - 2).to_string();
    DangerZone {
        rather: text_with(
            "clan_reset_all_warning",
            &[("tab", &text("clan_tab_seasons"))],
        ),
        starts_over: Asked::new(
            &format!(
                "{} {}",
                text("clan_confirm_desc_resetall_warning"),
                text("clan_confirm_desc_resetall")
            ),
            "clan_confirm_word_resetall",
        ),
        back_to: text_with(
            "clan_rollback_desc1",
            &[("current", &current), ("prev", &before)],
        ),
        restores: text_with(
            "clan_rollback_desc2",
            &[("current", &current), ("prevprev", &two_before)],
        ),
        takes_back: Asked::new(
            &text_with(
                "clan_confirm_desc_rollback",
                &[
                    ("prevprev", &two_before),
                    ("prev", &before),
                    ("current", &current),
                ],
            ),
            "clan_confirm_word_rollback",
        ),
        has_closing: season > 1,
    }
}
