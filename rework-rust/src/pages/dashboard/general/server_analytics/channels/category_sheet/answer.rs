//! What the bot answers to `/analytics/categories/{id}`.
use runique::prelude::*;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    pub range: Range,
    pub name: String,
    pub kpis: Figures,
    pub daily: Vec<ActiveDay>,
    pub series: Series,
    /// The days the voice is kept by channel.
    pub voice_history_days: u32,
    pub channels: Vec<Channel>,
    pub top_members: Vec<Member>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Range {
    pub days: u32,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Figures {
    pub messages: Compared,
    pub voice_minutes: Compared,
    pub active_members: f64,
    /// In percent of the server, as the voice.
    pub message_share: Compared,
    pub voice_share: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Compared {
    pub value: f64,
    pub previous: Option<f64>,
}

/// The members of a day, by what they did.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ActiveDay {
    pub text_only: f64,
    pub voice_only: f64,
    pub both: f64,
}

/// The period, and the one before it day for day.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Series {
    pub current: Vec<Day>,
    pub previous: Vec<Day>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Day {
    pub date_key: String,
    pub messages: f64,
    pub voice_minutes: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub messages: f64,
    pub voice_minutes: f64,
    pub last_active_date: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Member {
    pub user_id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub messages: f64,
    pub voice_minutes: f64,
}

impl Channel {
    pub fn is_voice(&self) -> bool {
        self.kind == "voice"
    }
}

impl ActiveDay {
    pub fn everyone(&self) -> f64 {
        self.text_only + self.voice_only + self.both
    }
}
