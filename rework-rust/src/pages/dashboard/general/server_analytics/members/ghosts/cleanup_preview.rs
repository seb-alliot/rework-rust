//! Who a cleanup would kick, before its number is written to confirm.
use chrono_tz::Tz;
use runique::prelude::{
    serde_json::{Error, Value, from_value},
    *,
};

use super::shown_parts::day_or_never;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text_with},
};

const TEXTS: &[&str] = &[
    "ghost_prune_confirm_label",
    "ghost_prune_confirm_mismatch",
    "ghost_prune_empty",
    "ghost_prune_truncated",
];

/// What the bot answers to `/ghost-members/prune/preview`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    candidates: Vec<CandidateAnswer>,
    protected_count: i64,
    truncated: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CandidateAnswer {
    user_id: String,
    username: String,
    display_name: Option<String>,
    last_any_activity_at: Option<String>,
}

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
    pub fn of(answer: Value, zone: &Tz) -> Result<Self, Error> {
        let answer: Answer = from_value(answer)?;
        let numbers = [
            ("n", &*answer.candidates.len().to_string()),
            ("p", &*answer.protected_count.to_string()),
        ];
        Ok(Self {
            summary: text_with("ghost_prune_summary", &numbers),
            is_truncated: answer.truncated,
            candidates: answer
                .candidates
                .into_iter()
                .map(|member| Candidate {
                    last_seen: day_or_never(member.last_any_activity_at.as_deref(), zone),
                    name: member
                        .display_name
                        .filter(|name| !name.is_empty())
                        .unwrap_or(member.username),
                    id: member.user_id,
                })
                .collect(),
            text: kept_texts(TEXTS),
        })
    }
}
