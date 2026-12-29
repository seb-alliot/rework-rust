//! What became of the events sent to a webhook.
use std::borrow::Cow;

use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    failure_texts,
    sending::{FAILED, PENDING, SUCCESS},
};
use base_writing::format::iso_date;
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

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveriesAnswer {
    pub deliveries: Vec<ListedDelivery>,
    pub next_cursor: Option<String>,
}

/// `listed`, for a page that reads it as JSON.
pub async fn page(db: &ADb, webhook_id: &str, asked: &Asked) -> Result<Value, DbErr> {
    Ok(json!(listed(db, webhook_id, asked).await?))
}

/// A page of the deliveries of a webhook, the latest first.
pub async fn listed(db: &ADb, webhook_id: &str, asked: &Asked) -> Result<DeliveriesAnswer, DbErr> {
    let mut deliveries = search!(Entity => WebhookId eq webhook_id, desc CreatedAt, desc Id)
        .into_select()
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
        ]);
    if [SUCCESS, FAILED, PENDING].contains(&asked.status.as_str()) {
        deliveries = deliveries.filter(Column::Status.eq(asked.status.as_str()));
    }
    if !asked.event.is_empty() {
        deliveries = deliveries.filter(Column::Event.eq(asked.event.as_str()));
    }
    if !asked.cursor.is_empty() {
        let last = search!(Entity => Id eq asked.cursor.as_str(), WebhookId eq webhook_id)
            .into_select()
            .select_only()
            .column(Column::CreatedAt)
            .into_tuple::<NaiveDateTime>()
            .one(db)
            .await?;
        // Deleted since, or another webhook's.
        let Some(last) = last else {
            return Ok(DeliveriesAnswer::default());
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
        .limit(PAGE as u64 + 1)
        .into_tuple()
        .all(db)
        .await?;
    let has_more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let next = rows.last().filter(|_| has_more).map(|row| row.0.clone());
    let deliveries = rows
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
    Ok(DeliveriesAnswer {
        deliveries,
        next_cursor: next,
    })
}

/// The delivery `id` of a webhook, with what was sent and answered.
pub async fn find(db: &ADb, webhook_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => Id eq id, WebhookId eq webhook_id)
        .first(db)
        .await
}

/// `ShownDelivery`, for a page that reads it as JSON.
pub fn delivery_as_json(delivery: &Model) -> Value {
    json!(ShownDelivery::of(delivery))
}

/// A delivery with what was sent and answered.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDelivery<'a> {
    id: &'a str,
    webhook_id: &'a str,
    guild_id: &'a str,
    event: &'a str,
    payload: &'a Value,
    status: &'a str,
    attempts: i32,
    next_attempt_at: Option<String>,
    response_status: Option<i32>,
    /// What was answered, or why nothing was.
    response_body: Option<Cow<'a, str>>,
    duration_ms: Option<i32>,
    delivered_at: Option<String>,
    created_at: String,
}

impl<'a> ShownDelivery<'a> {
    pub fn of(delivery: &'a Model) -> Self {
        Self {
            id: &delivery.id,
            webhook_id: &delivery.webhook_id,
            guild_id: &delivery.guild_id,
            event: &delivery.event,
            payload: &delivery.payload,
            status: &delivery.status,
            attempts: delivery.attempts,
            next_attempt_at: delivery.next_attempt_at.as_ref().map(iso_date),
            response_status: delivery.response_status,
            response_body: delivery.response_body.as_deref().map(|body| {
                if delivery.response_status.is_some() {
                    body.into()
                } else {
                    failure_texts::translated(body)
                }
            }),
            duration_ms: delivery.duration_ms,
            delivered_at: delivery.delivered_at.as_ref().map(iso_date),
            created_at: iso_date(&delivery.created_at),
        }
    }
}
