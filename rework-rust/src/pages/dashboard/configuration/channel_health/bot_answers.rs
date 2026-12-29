//! What the bot answers about the health of the channels.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::channels::{ALERTS, Archived, Channel, Count, OUTCOMES, Raised, STATES, percent_of};
use forms_channels_management::Limits;
use tools::{
    page::page_links::channel_sheet,
    writing::translated_texts::{day, decimal, number, text, text_with},
};

/// `/channel-health`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) config: Option<Settings>,
    pub(super) pending_alerts: Vec<Alert>,
    pub(super) history: Vec<Alert>,
    pub(super) archives: Vec<Archive>,
}

/// A channel Kotbo archived, which can be restored.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Archive {
    channel_id: String,
    channel_name: String,
    archived_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub(super) enabled: bool,
    #[serde(flatten)]
    pub(super) limits: Limits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Alert {
    pub(super) id: String,
    channel_id: String,
    channel_name: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    pub(super) status: String,
    reason: Option<String>,
    confidence: f64,
    avg_msg_per_day: Option<f64>,
    unique_users_avg: Option<f64>,
    analysis_period: i64,
    created_at: DateTime<Utc>,
}

/// `/channel-health/analyse`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Analysis {
    pub(super) channels: Vec<Measured>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Measured {
    channel_id: String,
    channel_name: String,
    pub(super) status: String,
    avg_msg_per_day: f64,
    unique_users_avg: f64,
    total_messages: i64,
    trend: String,
    /// `None` when a limit set to zero leaves none to give.
    confidence: Option<f64>,
}

impl Analysis {
    pub(super) fn counts(&self) -> Vec<Count> {
        STATES
            .into_iter()
            .map(|(state, label, icon, tone)| Count {
                label: text(label),
                icon,
                tone,
                count: number(self.channels.iter().filter(|c| c.status == state).count() as i64),
            })
            .collect()
    }
}

impl Measured {
    pub(super) fn shown(self, guild_id: &str) -> Channel {
        let (_, label, _, tone) = STATES
            .into_iter()
            .find(|(state, ..)| *state == self.status)
            .unwrap_or(STATES[0]);
        Channel {
            sheet: channel_sheet(guild_id, &self.channel_id),
            id: self.channel_id,
            name: self.channel_name,
            state: text(label),
            tone,
            a_day: decimal(self.avg_msg_per_day, 1),
            users: decimal(self.unique_users_avg, 0),
            messages: number(self.total_messages),
            trend: match self.trend.as_str() {
                "UP" => "trending-up",
                "DOWN" => "trending-down",
                _ => "arrow-right",
            },
            confidence: self.confidence.map_or_else(|| "—".to_string(), percent_of),
            may_split: self.status == "OVERLOADED",
            may_archive: self.status == "DEAD",
        }
    }
}

impl Archive {
    pub(super) fn shown(self, guild_id: &str, zone: &Tz) -> Archived {
        let date = day(&self.archived_at, zone);
        Archived {
            sheet: channel_sheet(guild_id, &self.channel_id),
            id: self.channel_id,
            channel: self.channel_name,
            date: text_with("channel_health_archived_on", &[("date", &date)]),
        }
    }
}

impl Alert {
    pub(super) fn shown(self, guild_id: &str, zone: &Tz) -> Raised {
        let kind = ALERTS.iter().find(|(kind, _)| *kind == self.kind);
        let outcome = OUTCOMES.iter().find(|(status, ..)| *status == self.status);
        let mut facts = Vec::new();
        if let Some(a_day) = self.avg_msg_per_day {
            let count = decimal(a_day, 1);
            facts.push(text_with(
                "channel_health_msg_per_day",
                &[("count", &count)],
            ));
        }
        if let Some(users) = self.unique_users_avg {
            let count = decimal(users, 0);
            facts.push(text_with("channel_health_users_avg", &[("count", &count)]));
        }
        facts.push(text_with(
            "channel_health_analysis_period",
            &[("days", &self.analysis_period.to_string())],
        ));
        Raised {
            id: self.id,
            sheet: channel_sheet(guild_id, &self.channel_id),
            channel: self.channel_name.unwrap_or(self.channel_id),
            kind: kind.map_or(self.kind, |(_, name)| text(name)),
            reason: self.reason,
            confidence: percent_of(self.confidence),
            facts,
            status: outcome.map_or(self.status, |(_, name, _)| text(name)),
            tone: outcome.map_or("neutral", |(.., tone)| tone),
            date: day(&self.created_at, zone),
        }
    }
}
