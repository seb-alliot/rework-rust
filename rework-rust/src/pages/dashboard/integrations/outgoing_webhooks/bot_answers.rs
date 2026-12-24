//! What the bot answers about the webhooks.
use runique::prelude::{serde_json::Value, *};

use pages_core::dashboard::shared::writing::translated_texts::text_with;

/// What `hooks::all` gives.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) webhooks: Vec<Webhook>,
    pub(super) catalog: Vec<Event>,
    pub(super) limits: Limits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Limits {
    pub(super) max_webhooks: usize,
    pub(super) max_attempts: i64,
    pub(super) retention_days: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Webhook {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) url: String,
    pub(super) events: Vec<String>,
    pub(super) enabled: bool,
    pub(super) disabled_reason: Option<String>,
    pub(super) consecutive_failures: i64,
    pub(super) last_delivery_at: Option<DateTime<Utc>>,
    pub(super) last_status_code: Option<i64>,
    pub(super) created_at: DateTime<Utc>,
    pub(super) last24h: LastDay,
}

#[derive(Deserialize)]
pub(super) struct LastDay {
    pub(super) success: i64,
    pub(super) failed: i64,
    pub(super) pending: i64,
}

#[derive(Deserialize)]
pub(super) struct Event {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) category: String,
    pub(super) description: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Deliveries {
    pub(super) deliveries: Vec<Delivery>,
    pub(super) next_cursor: Option<String>,
}

/// Its request and its answer are only read for the open one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Delivery {
    pub(super) id: String,
    pub(super) event: String,
    pub(super) status: String,
    pub(super) attempts: i64,
    pub(super) response_status: Option<i64>,
    pub(super) duration_ms: Option<i64>,
    pub(super) next_attempt_at: Option<DateTime<Utc>>,
    pub(super) created_at: DateTime<Utc>,
    pub(super) payload: Option<Value>,
    pub(super) response_body: Option<String>,
}

impl Answer {
    /// Why no other can be added.
    pub(super) fn full(&self) -> Option<String> {
        let most = self.limits.max_webhooks;
        (self.webhooks.len() >= most)
            .then(|| text_with("owh_reason_limit", &[("max", &most.to_string())]))
    }
}
