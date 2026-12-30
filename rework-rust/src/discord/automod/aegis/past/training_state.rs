//! How far the sending of a server's old messages is, as the console of the administrators
//! shows it.
// Bot: aegisTrainingSync.ts, `readTrainingSync`, `isStale`, `nextState`.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::json, *},
};

use base_database::db::now;
use base_writing::{format::iso_date, sent_values::date_in};
use entities_protection::aegis_config::{ActiveModel, Model};

/// A sending that wrote nothing for so long was cut.
const STALE_AFTER: TimeDelta = TimeDelta::minutes(2);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Pending,
    InProgress,
    Completed,
    Failed,
    Cancelled,
}

/// The channel being read, and the last message read: from the last to the first.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnderWay {
    pub channel_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub before: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub status: Status,
    pub started_at: String,
    pub heartbeat_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The channels are read by identifier: all are done up to this one.
    #[serde(default)]
    pub done_through: Option<String>,
    #[serde(default)]
    pub current: Option<UnderWay>,
    #[serde(default)]
    pub channels_total: usize,
    #[serde(default)]
    pub channels_done: usize,
    #[serde(default)]
    pub channels_skipped: usize,
    /// The messages read.
    #[serde(default)]
    pub scanned: u64,
    /// Those that were put in the queue.
    #[serde(default)]
    pub queued: u64,
}

pub fn moment() -> String {
    iso_date(&now())
}

impl State {
    /// `None` when there is none, or one that can't be read.
    pub fn of(row: &Model) -> Option<Self> {
        serde_json::from_value(row.training_sync.clone()?).ok()
    }

    fn new() -> Self {
        let now = moment();
        Self {
            status: Status::Pending,
            started_at: now.clone(),
            heartbeat_at: now,
            completed_at: None,
            error: None,
            done_through: None,
            current: None,
            channels_total: 0,
            channels_done: 0,
            channels_skipped: 0,
            scanned: 0,
            queued: 0,
        }
    }

    /// Whether something still writes it, here or in the other bot.
    pub fn is_alive(&self) -> bool {
        let last = date_in(&self.heartbeat_at);
        matches!(self.status, Status::InProgress | Status::Pending)
            && last.is_some_and(|last| now() - last <= STALE_AFTER)
    }

    /// Ended, all is read again; cut, it goes on from where it was.
    pub fn after(previous: Option<Self>) -> Self {
        match previous {
            Some(cut) if !matches!(cut.status, Status::Completed | Status::Cancelled) => Self {
                status: Status::Pending,
                error: None,
                completed_at: None,
                heartbeat_at: moment(),
                ..cut
            },
            _ => Self::new(),
        }
    }

    /// Writes it, with the moment that says it is alive.
    pub async fn write(&mut self, db: &ADb, guild_id: &str) -> Result<(), DbErr> {
        self.heartbeat_at = moment();
        let changed = ActiveModel {
            guild_id: Set(guild_id.to_string()),
            training_sync: Set(Some(json!(self))),
            ..Default::default()
        };
        changed.update(db).await?;
        Ok(())
    }
}
