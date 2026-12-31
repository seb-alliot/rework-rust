//! How much a message looks like spam, from 0 to 100, and what the server does of it. Nothing
//! here asks Discord nor the database.
// Bot: spam/types.ts, spam/scoring.ts, `evaluateMessage`.
mod likeness;
pub mod normal_form;
mod scoring;
mod signals;

use runique::{
    prelude::{Arc, HashMap},
    translation::Lang,
};

use entities_protection::spam_detection_config::Model as Settings;

pub use scoring::Verdict;
pub use signals::{Family, Kind, Signal};

/// A message as it is remembered. Times are in milliseconds.
pub struct Written {
    pub at: i64,
    pub channel_id: String,
    /// See [`normal_form::normal_form`].
    pub normal_form: String,
    pub has_file: bool,
}

/// What the member did just before the message.
pub struct Before {
    /// The oldest first.
    pub messages: Vec<Arc<Written>>,
    pub last_typing_at: Option<i64>,
    /// When they started to type what they just sent.
    pub typing_since: Option<i64>,
    /// Whether Discord ever told of somebody typing on the server: without it, not having
    /// typed says nothing.
    pub is_typing_told: bool,
}

/// What makes a member believed.
pub struct Trust {
    /// In milliseconds, as the next one.
    pub account_age: Option<i64>,
    pub member_for: Option<i64>,
    pub message_count: i32,
    pub has_role: bool,
    /// One of those of the staff, or the one given for reading the rules.
    pub has_trusted_role: bool,
}

pub struct Judged<'a> {
    pub message: &'a Written,
    pub content: &'a str,
    /// The members and the roles, each once.
    pub mentions: usize,
    /// Whether everyone was really notified.
    pub notifies_everyone: bool,
    pub before: &'a Before,
    pub trust: &'a Trust,
    pub settings: &'a Settings,
    pub lang: Lang,
}

/// `weights`: what each signal weighs on the server, 1 for those not named.
pub fn judge(judged: &Judged<'_>, weights: &HashMap<String, f64>) -> Verdict {
    scoring::weigh(signals::found_in(judged), judged, weights)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Only kept for the staff to judge.
    Log,
    Delete,
    TimeOut,
    Ban,
}

impl Action {
    /// What the server does from this score on; `None` for nothing at all.
    pub fn reached(score: i32, settings: &Settings) -> Option<Self> {
        let steps = [
            (settings.ban_threshold, Self::Ban),
            (settings.timeout_threshold, Self::TimeOut),
            (settings.delete_threshold, Self::Delete),
            (settings.log_threshold, Self::Log),
        ];
        let reached = steps.into_iter().find(|(least, _)| score >= *least);
        reached.map(|(_, action)| action)
    }

    /// As written in the samples.
    pub fn name(self) -> &'static str {
        match self {
            Self::Log => "LOG",
            Self::Delete => "DELETE",
            Self::TimeOut => "TIMEOUT",
            Self::Ban => "BAN",
        }
    }
}
