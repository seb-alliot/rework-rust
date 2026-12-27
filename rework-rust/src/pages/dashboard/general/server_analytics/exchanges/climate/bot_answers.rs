//! What the bot answers about the climate of the exchanges.
use runique::prelude::*;

/// What the bot answers to `/analytics/climate`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) enabled: bool,
    pub(super) current: Summary,
    pub(super) previous: Summary,
    pub(super) daily: Vec<Day>,
    pub(super) previous_daily: Vec<Day>,
    /// By day from Monday, then by hour, in UTC.
    pub(super) heatmap: Vec<Vec<Slot>>,
    pub(super) topics: Topics,
    pub(super) channels: Vec<Channel>,
    pub(super) members: Vec<Member>,
    pub(super) detections: Detections,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Summary {
    pub(super) analyzed: f64,
    pub(super) toxic: f64,
    pub(super) severe: f64,
    pub(super) toxic_rate: Option<f64>,
    pub(super) avg_toxicity: Option<f64>,
    pub(super) emotion_analyzed: f64,
    pub(super) emotions: HashMap<String, f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) analyzed: f64,
    pub(super) toxic: f64,
    pub(super) toxic_rate: Option<f64>,
    pub(super) avg_toxicity: Option<f64>,
    pub(super) joy: f64,
    pub(super) surprise: f64,
    pub(super) sad: f64,
    pub(super) fear: f64,
    pub(super) anger: f64,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub(super) struct Slot {
    pub(super) analyzed: f64,
    pub(super) toxic: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Channel {
    pub(super) name: Option<String>,
    pub(super) analyzed: f64,
    pub(super) toxic: f64,
    pub(super) toxic_rate: Option<f64>,
    pub(super) avg_toxicity: Option<f64>,
    pub(super) dominant: Option<String>,
    pub(super) spark: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Member {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) avatar: Option<String>,
    pub(super) toxic: f64,
    pub(super) toxic_rate: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Detections {
    pub(super) by_kind: HashMap<String, f64>,
    pub(super) by_status: HashMap<String, f64>,
    pub(super) total: f64,
    pub(super) false_positive_rate: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Topics {
    pub(super) classified: f64,
    pub(super) items: Vec<Topic>,
    /// The main topic of each channel.
    pub(super) channels: Vec<ChannelTopic>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Topic {
    pub(super) topic: String,
    pub(super) messages: f64,
    pub(super) share: Option<f64>,
    pub(super) previous_share: Option<f64>,
    pub(super) spark: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ChannelTopic {
    pub(super) name: Option<String>,
    pub(super) topic: String,
}
