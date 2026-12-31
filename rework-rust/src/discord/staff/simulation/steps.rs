//! The steps of a scenario, as the dashboard saves them (`packages/shared/src/simulation`).
use runique::prelude::{Deserialize, serde_json::Value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    /// The fake member the incident shows under.
    pub author_name: String,
    #[serde(default)]
    pub author_avatar_url: Option<String>,
    pub content: String,
    /// How long after the incident before.
    #[serde(default)]
    pub delay_seconds: f64,
    pub expected: Expected,
    /// Given for a perfect answer.
    pub points: f64,
    /// Told in the report when the step was failed.
    #[serde(default)]
    pub hint: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Expected {
    pub action: String,
    /// How long, when a mute is expected.
    #[serde(default)]
    pub mute_minutes: Option<f64>,
    #[serde(default)]
    pub mute_tolerance_minutes: Option<f64>,
}

impl Step {
    pub fn most_points(&self) -> f64 {
        self.points.max(0.0)
    }
}

/// None for steps that can't be read: nothing can be played.
pub fn read(saved: &Value) -> Vec<Step> {
    Vec::deserialize(saved).unwrap_or_default()
}
