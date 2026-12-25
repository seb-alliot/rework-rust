//! What became of the events sent to a webhook.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::sending::{FAILED, PENDING, SUCCESS};
use base::common::writing::format::iso_date;
use entities_channels::outgoing_webhook_delivery::{Column, Entity, Model};

/// How long the bot keeps them, in days.
pub const KEPT_DAYS: u32 = 30;
const PAGE: usize = 50;

/// Which deliveries to show. An empty field asks for nothing.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    pub status: String,
    pub event: String,
    /// The last delivery of the page before.
    pub cursor: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedDelivery {
    pub id: String,
    pub event: String,
    pub status: String,
    pub attempts: i32,
    pub response_status: Option<i32>,
    pub duration_ms: Option<i32>,
    pub next_attempt_at: Option<String>,
    pub delivered_at: Option<String>,
    pub created_at: String,
}

/// A page of the deliveries of a webhook, the latest first.
pub async fn page(db: &ADb, webhook_id: &str, asked: &Asked) -> Result<Value, DbErr> {
    let mut deliveries = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::Event,
            Column::Status,
            Column::Attempts,
            Column::ResponseStatus,
            Column::DurationMs,
            Column::NextAttemptAt,
            Column::DeliveredAt,
            Column::CreatedAt,
        ])
        .filter(Column::WebhookId.eq(webhook_id));
    if [SUCCESS, FAILED, PENDING].contains(&asked.status.as_str()) {
        deliveries = deliveries.filter(Column::Status.eq(asked.status.as_str()));
    }
    if !asked.event.is_empty() {
        deliveries = deliveries.filter(Column::Event.eq(asked.event.as_str()));
    }
    if !asked.cursor.is_empty() {
        let last = Entity::find()
            .select_only()
            .column(Column::CreatedAt)
            .filter(Column::Id.eq(asked.cursor.as_str()))
            .filter(Column::WebhookId.eq(webhook_id))
            .into_tuple::<NaiveDateTime>()
            .one(db)
            .await?;
        // Deleted since, or another webhook's.
        let Some(last) = last else {
            return Ok(json!({ "deliveries": [], "nextCursor": null }));
        };
        deliveries = deliveries.filter(
            Condition::any().add(Column::CreatedAt.lt(last)).add(
                Condition::all()
                    .add(Column::CreatedAt.eq(last))
                    .add(Column::Id.lt(asked.cursor.as_str())),
            ),
        );
    }
    type Row = (
        String,
        String,
        String,
        i32,
        Option<i32>,
        Option<i32>,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
        NaiveDateTime,
    );
    // One more than the page tells whether there is a next one.
    let mut rows: Vec<Row> = deliveries
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(PAGE as u64 + 1)
        .into_tuple()
        .all(db)
        .await?;
    let has_more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let next = rows.last().filter(|_| has_more).map(|row| row.0.clone());
    let deliveries: Vec<_> = rows
        .into_iter()
        .map(
            |(id, event, status, attempts, code, duration, next, delivered, created)| {
                ListedDelivery {
                    id,
                    event,
                    status,
                    attempts,
                    response_status: code,
                    duration_ms: duration,
                    next_attempt_at: next.as_ref().map(iso_date),
                    delivered_at: delivered.as_ref().map(iso_date),
                    created_at: iso_date(&created),
                }
            },
        )
        .collect();
    Ok(json!({ "deliveries": deliveries, "nextCursor": next }))
}

/// The delivery `id` of a webhook, with what was sent and answered.
pub async fn find(db: &ADb, webhook_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => Id eq id, WebhookId eq webhook_id)
        .first(db)
        .await
}

pub fn delivery_as_json(delivery: &Model) -> Value {
    json!({
        "id": delivery.id,
        "webhookId": delivery.webhook_id,
        "guildId": delivery.guild_id,
        "event": delivery.event,
        "payload": delivery.payload,
        "status": delivery.status,
        "attempts": delivery.attempts,
        "nextAttemptAt": delivery.next_attempt_at.as_ref().map(iso_date),
        "responseStatus": delivery.response_status,
        "responseBody": delivery.response_body,
        "durationMs": delivery.duration_ms,
        "deliveredAt": delivery.delivered_at.as_ref().map(iso_date),
        "createdAt": iso_date(&delivery.created_at),
    })
}
