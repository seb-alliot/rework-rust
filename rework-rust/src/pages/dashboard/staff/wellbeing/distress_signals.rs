//! The messages of the server where the bot saw words of distress. It keeps a
//! link to each, never its text; the cell opens a case from one or sets it
//! aside.
use chrono_tz::Tz;
use runique::prelude::*;

use super::saved::DistressSignal;
use crate::pages::dashboard::shared::translated_texts::{date_and_time, text_with};

/// As `wb_signals` of `components/wellbeing/distress_signals.html` takes it.
#[derive(Serialize)]
pub struct Signals {
    title: String,
    /// The title with `{count}` left in it, for the script which counts again.
    title_of: String,
    signals: Vec<Signal>,
}

#[derive(Serialize)]
struct Signal {
    id: String,
    user_id: String,
    name: String,
    /// The message on Discord.
    url: String,
    seen: String,
}

impl Signals {
    /// `None` when nothing waits: the page shows nothing of it.
    pub fn of(signals: Vec<DistressSignal>, zone: &Tz) -> Option<Self> {
        if signals.is_empty() {
            return None;
        }
        Some(Self {
            title: text_with("wb_signals_title", &[("count", &signals.len().to_string())]),
            title_of: text_with("wb_signals_title", &[("count", "{count}")]),
            signals: signals
                .into_iter()
                .map(|signal| Signal {
                    seen: date_and_time(&signal.created_at, zone),
                    id: signal.id,
                    user_id: signal.user_id,
                    name: signal.user_name,
                    url: signal.url,
                })
                .collect(),
        })
    }
}
