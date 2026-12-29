//! What the dashboard reads of the webhooks, never with a secret.
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::DerivePartialModel;

use super::{
    failure_texts,
    sending::{FAILED, PENDING, SUCCESS},
};
use base_writing::format::iso_date;
use entities_channels::outgoing_webhook::{Entity, Model};

/// The webhooks of a server, and what the form of one offers.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhooksAnswer {
    pub webhooks: Vec<ListedWebhook>,
    pub catalog: &'static [Value],
    pub limits: Limits,
    pub api_version: &'static str,
    pub ping_event: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub max_webhooks: u64,
    pub max_attempts: u32,
    pub retention_days: u32,
}

/// A webhook, with what it was sent since yesterday.
#[derive(Serialize)]
pub struct ListedWebhook {
    #[serde(flatten)]
    pub webhook: ShownWebhook,
    pub last24h: LastDay,
}

#[derive(Default, Serialize)]
pub struct LastDay {
    pub success: i64,
    pub failed: i64,
    pub pending: i64,
}

impl LastDay {
    /// What became of the events sent to the webhook `id`, among the counts of all.
    pub(super) fn of(id: &str, counts: &[(String, String, i64)]) -> Self {
        let mut day = Self::default();
        for (_, status, deliveries) in counts.iter().filter(|(of, ..)| of == id) {
            match status.as_str() {
                SUCCESS => day.success += deliveries,
                FAILED => day.failed += deliveries,
                PENDING => day.pending += deliveries,
                _ => {}
            }
        }
        day
    }
}

#[derive(DerivePartialModel, Serialize)]
#[sea_orm(entity = "Entity")]
#[serde(rename_all = "camelCase")]
pub struct ShownWebhook {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(serialize_with = "or_none_chosen")]
    pub events: Option<Vec<String>>,
    pub enabled: bool,
    #[serde(serialize_with = "translated_if_any")]
    pub disabled_reason: Option<String>,
    pub consecutive_failures: i32,
    #[serde(serialize_with = "date_if_any")]
    pub last_delivery_at: Option<NaiveDateTime>,
    pub last_status_code: Option<i32>,
    pub created_by_id: String,
    #[serde(serialize_with = "date")]
    pub created_at: NaiveDateTime,
}

impl From<Model> for ShownWebhook {
    fn from(webhook: Model) -> Self {
        Self {
            id: webhook.id,
            name: webhook.name,
            url: webhook.url,
            events: webhook.events,
            enabled: webhook.enabled,
            disabled_reason: webhook.disabled_reason,
            consecutive_failures: webhook.consecutive_failures,
            last_delivery_at: webhook.last_delivery_at,
            last_status_code: webhook.last_status_code,
            created_by_id: webhook.created_by_id,
            created_at: webhook.created_at,
        }
    }
}

fn or_none_chosen<S: Serializer>(events: &Option<Vec<String>>, to: S) -> Result<S::Ok, S::Error> {
    events.as_deref().unwrap_or_default().serialize(to)
}

fn translated_if_any<S: Serializer>(why: &Option<String>, to: S) -> Result<S::Ok, S::Error> {
    let why = why.as_deref().map(failure_texts::translated);
    why.serialize(to)
}

fn date<S: Serializer>(date: &NaiveDateTime, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(&iso_date(date))
}

fn date_if_any<S: Serializer>(date: &Option<NaiveDateTime>, to: S) -> Result<S::Ok, S::Error> {
    date.as_ref().map(iso_date).serialize(to)
}
