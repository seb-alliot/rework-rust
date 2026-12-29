//! Who a cleanup would kick, before its number is written to confirm.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use guild_members::directory::ghost_members::Preview;
use server_analytics_frame::drawing::dates::written_day;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text, text_with},
};

const TEXTS: &[&str] = &[
    "ghost_prune_confirm_label",
    "ghost_prune_confirm_mismatch",
    "ghost_prune_empty",
    "ghost_prune_truncated",
];

/// What `pages/dashboard/general/_silent_cleanup_preview.html` shows.
#[derive(Serialize)]
pub struct CleanupPreview {
    summary: String,
    is_truncated: bool,
    candidates: Vec<Candidate>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Candidate {
    id: String,
    name: String,
    last_seen: String,
}

impl CleanupPreview {
    pub fn of(found: Preview, zone: &Tz) -> Self {
        let numbers = [
            ("n", &*found.candidates.len().to_string()),
            ("p", &*found.protected_count.to_string()),
        ];
        Self {
            summary: text_with("ghost_prune_summary", &numbers),
            is_truncated: found.truncated,
            candidates: found
                .candidates
                .into_iter()
                .map(|member| Candidate {
                    last_seen: member.last_any_activity_at.map_or_else(
                        || text("ghost_never"),
                        |at| written_day(&at.0.and_utc(), zone),
                    ),
                    name: member
                        .display_name
                        .filter(|name| !name.is_empty())
                        .unwrap_or(member.username),
                    id: member.user_id,
                })
                .collect(),
            text: kept_texts(TEXTS),
        }
    }
}
