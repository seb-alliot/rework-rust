//! The messages of the server where the bot saw words of distress. It keeps a
//! link to each, never its text; the cell opens a case from one or sets it
//! aside.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use crate::saved::DistressSignal;
use tools::writing::translated_texts::{date_and_time, text_with};

/// As `wb_signals` of `components/wellbeing/distress_signals.html` takes it.
#[derive(Serialize)]
pub struct Signals<'a> {
    title: String,
    signals: Vec<Signal<'a>>,
}

#[derive(Serialize)]
struct Signal<'a> {
    id: &'a str,
    user_id: &'a str,
    name: &'a str,
    /// The message on Discord.
    url: &'a str,
    seen: String,
}

impl<'a> Signals<'a> {
    /// `None` when nothing waits: the page shows nothing of it.
    pub fn of(signals: &'a [DistressSignal], zone: &Tz) -> Option<Self> {
        if signals.is_empty() {
            return None;
        }
        Some(Self {
            title: text_with("wb_signals_title", &[("count", &signals.len().to_string())]),
            signals: signals
                .iter()
                .map(|signal| Signal {
                    seen: date_and_time(&signal.created_at, zone),
                    id: &signal.id,
                    user_id: &signal.user_id,
                    name: &signal.user_name,
                    url: &signal.url,
                })
                .collect(),
        })
    }
}
