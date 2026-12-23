//! What is answered about the server's health: `/pulse`, `/predictions` and
//! the alert rules on the score.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

/// `/pulse`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pulse {
    pub has_data: bool,
    /// The last full day.
    pub current: Snapshot,
    /// The day under way, which compares to no other.
    pub today: Option<Snapshot>,
    pub history: Vec<Point>,
    pub metrics: Metrics,
    pub bump_status: Option<Bump>,
    pub benchmark: Option<Benchmark>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    pub date_key: String,
    #[serde(flatten)]
    pub scores: Scores,
    pub trend: String,
    pub trend_delta: f64,
    pub alerts: Vec<Alert>,
    pub confidence: Option<f64>,
    pub factors: Option<Vec<Factor>>,
}

#[derive(Clone, Copy, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Scores {
    pub score: f64,
    pub activity_score: f64,
    pub engagement_score: f64,
    pub growth_score: f64,
    pub moderation_score: f64,
    pub health_score: f64,
}

#[derive(Clone, Copy, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Metrics {
    pub total_messages: f64,
    pub total_voice_minutes: f64,
    pub active_members: f64,
    pub total_members: f64,
    pub members_joined: f64,
    pub members_left: f64,
    pub sanctions_count: f64,
    pub tickets_resolved: f64,
    pub tickets_open: f64,
}

/// A day of the history.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Point {
    pub date_key: String,
    #[serde(flatten)]
    pub scores: Scores,
    #[serde(flatten)]
    pub metrics: Metrics,
    pub alerts: Option<Vec<Alert>>,
}

#[derive(Clone, Deserialize)]
pub struct Alert {
    pub code: Option<String>,
    pub severity: String,
    /// In French, for the alerts older than the codes.
    pub message: String,
    pub params: Option<HashMap<String, Value>>,
}

/// Why the score is what it is.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Factor {
    pub key: String,
    pub dimension: String,
    pub score: f64,
    pub weight: f64,
    /// Points won or lost on a neutral score.
    pub impact: f64,
    pub value: f64,
    pub reference: Option<f64>,
    /// `server`: against the server's habits, else a common mark.
    pub reference_kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bump {
    pub provider_label: String,
    pub next_bump_at: DateTime<Utc>,
    pub overdue: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Benchmark {
    pub percentile: f64,
    pub peers: i64,
    pub min_members: i64,
    pub max_members: i64,
}

/// `/predictions`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Predictions {
    pub has_data: bool,
    pub observed_days: i64,
    pub members_trend: Vec<TrendPoint>,
    pub messages_trend: Vec<TrendPoint>,
    pub voice_trend: Vec<TrendPoint>,
    pub growth_forecast: Growth,
    pub anomalies: Vec<Anomaly>,
    pub seasonality: Seasonality,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub date_key: String,
    pub value: f64,
    #[serde(default)]
    pub predicted: bool,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Growth {
    pub predicted7d: f64,
    pub predicted30d: f64,
    /// Out of 100.
    pub confidence: f64,
    pub daily_net: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anomaly {
    #[serde(rename = "type")]
    pub kind: String,
    pub metric: String,
    pub severity: String,
    pub date_key: String,
    pub value: f64,
    pub expected_range: ExpectedRange,
}

#[derive(Deserialize)]
pub struct ExpectedRange {
    pub min: f64,
    pub max: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seasonality {
    pub busiest_day: String,
    pub quietest_day: String,
    pub busiest_hour: i64,
    pub quietest_hour: i64,
    /// From Sunday on.
    pub weekday_averages: Vec<f64>,
    pub hourly_averages: Vec<f64>,
    pub low_confidence: bool,
}

/// `/analytics/alerts`.
#[derive(Deserialize)]
pub struct Alerting {
    pub rules: Vec<Rule>,
}

#[derive(Deserialize)]
pub struct Rule {
    pub metric: String,
    pub threshold: f64,
    pub enabled: bool,
}
