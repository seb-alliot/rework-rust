//! The message that tells the servers their Wrapped is out: whether the bot sends
//! it now, and what became of it on each server.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::NOTHING;
use administration_frame::{figures::ZONE, visit::Visit};
use administration_servers::wrapped::announcement as announcements;
use tools::{
    answers::route_answers::read_long_answer_or_say,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{number, text, text_with},
    },
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    announce_at: DateTime<Utc>,
    window_open: bool,
    /// How many servers are at each status.
    counts: BTreeMap<String, i64>,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    guild_id: Option<String>,
    status: String,
    attempts: i64,
    reason: Option<String>,
    at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Announcement {
    /// Why nothing is known of it.
    failure: Option<String>,
    state: Option<State>,
}

#[derive(Serialize)]
struct State {
    is_open: bool,
    /// The day it goes out.
    launches: LocalDate,
    counts: Vec<Badge>,
    title: String,
    rows: Vec<Row>,
}

/// As `admin_badge` takes it.
#[derive(Serialize)]
pub(super) struct Badge {
    pub(super) label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Row {
    guild_id: String,
    status: Badge,
    tries: i64,
    reason: String,
    at: LocalDate,
}

impl Announcement {
    pub async fn read(visit: &Visit) -> Self {
        let status = announcements::read_status(visit.engine(), visit.admin());
        match read_long_answer_or_say::<Status>(status).await {
            Ok(status) => Self {
                failure: None,
                state: Some(State::of(status)),
            },
            Err(why) => Self {
                failure: Some(why),
                state: None,
            },
        }
    }
}

fn precise(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::Precise, &ZONE)
}

impl State {
    fn of(status: Status) -> Self {
        let count = number(status.entries.len() as i64);
        Self {
            is_open: status.window_open,
            launches: precise(&status.announce_at),
            counts: status
                .counts
                .iter()
                .map(|(status, count)| Badge::of(status).with(*count))
                .collect(),
            title: text_with("cns_wrp_announced_title", &[("n", &count)]),
            rows: status.entries.into_iter().map(Row::of).collect(),
        }
    }
}

impl Badge {
    pub(super) fn of(status: &str) -> Self {
        let (name, tone) = match status {
            "SENT" => ("adm_announce_sent", "success"),
            "ALREADY" => ("adm_announce_already", "neutral"),
            "PENDING" | "BUSY" => ("adm_announce_pending", "warning"),
            "SKIPPED" => ("adm_announce_skipped", "neutral"),
            "FAILED" => ("adm_announce_failed", "danger"),
            unknown => {
                return Self {
                    label: unknown.to_string(),
                    tone: "neutral",
                };
            }
        };
        Self {
            label: text(name),
            tone,
        }
    }

    fn with(self, count: i64) -> Self {
        self.because(&number(count))
    }

    pub(super) fn because(self, how: &str) -> Self {
        Self {
            label: text_with("cns_wrp_did", &[("what", &self.label), ("how", how)]),
            ..self
        }
    }
}

impl Row {
    fn of(entry: Entry) -> Self {
        let or_nothing = |value: Option<String>| value.unwrap_or_else(|| NOTHING.to_string());
        Self {
            guild_id: or_nothing(entry.guild_id),
            status: Badge::of(&entry.status),
            tries: entry.attempts,
            reason: or_nothing(entry.reason),
            at: precise(&entry.at),
        }
    }
}
