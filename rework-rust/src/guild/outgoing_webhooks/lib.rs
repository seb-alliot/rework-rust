//! `/api/dashboard/guilds/{guild_id}/outgoing-webhooks`: where the events of the
//! server are sent. For administrators only, even to read: it tells where the
//! members' data goes, and the log holds this data.
mod address;
mod events;
pub mod formulaires;
pub mod log;
mod routes;
mod secret;
mod sending;
mod webhook_writes;

use chrono::TimeDelta;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_channels::{
    outgoing_webhook::{Entity, Model},
    outgoing_webhook_delivery as delivery,
};
use guild_core::{access::InGuild, journal};
use secret::read_secret;
use webhook_writes::MOST_WEBHOOKS;

pub use self::sending::MOST_FAILURES;
pub use routes::routes;
pub use secret::{reveal, rotate_secret};
pub use webhook_writes::{change, create, remove};

/// In UTF-16 units.
pub const LONGEST_NAME: usize = 60;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    check_admin(&member)?;
    Ok(Json(all_webhooks(&engine.db, &member.guild_id).await?).into_response())
}

/// The webhooks of the server and what the form of one offers.
pub async fn all_webhooks(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
    let webhooks = search!(Entity => GuildId eq guild_id, asc CreatedAt).all(db);
    let last_day = delivery::Entity::find()
        .select_only()
        .columns([delivery::Column::WebhookId, delivery::Column::Status])
        .column_as(delivery::Column::Id.count(), "deliveries")
        .filter(delivery::Column::GuildId.eq(guild_id))
        .filter(delivery::Column::CreatedAt.gte(now() - TimeDelta::days(1)))
        .group_by(delivery::Column::WebhookId)
        .group_by(delivery::Column::Status)
        .into_tuple::<(String, String, i64)>()
        .all(db);
    let (webhooks, last_day) = tokio::try_join!(webhooks, last_day)?;
    let webhooks: Vec<Value> = webhooks
        .iter()
        .map(|webhook| {
            let count = |status: &str| -> i64 {
                last_day
                    .iter()
                    .filter(|(id, of, _)| *id == webhook.id && of == status)
                    .map(|(.., deliveries)| deliveries)
                    .sum()
            };
            with_last_day(
                webhook,
                count(sending::SUCCESS),
                count(sending::FAILED),
                count(sending::PENDING),
            )
        })
        .collect();
    Ok(json!({
        "webhooks": webhooks,
        "catalog": *events::CATALOG,
        "limits": {
            "maxWebhooks": MOST_WEBHOOKS,
            "maxAttempts": sending::MOST_ATTEMPTS,
            "retentionDays": log::KEPT_DAYS,
        },
        "apiVersion": events::API_VERSION,
        "pingEvent": events::PING,
    }))
}

/// A webhook as the dashboard reads it, without its secret.
fn webhook_as_json(webhook: &Model) -> Value {
    json!({
        "id": webhook.id,
        "name": webhook.name,
        "url": webhook.url,
        "events": webhook.events.as_deref().unwrap_or_default(),
        "enabled": webhook.enabled,
        "disabledReason": webhook.disabled_reason,
        "consecutiveFailures": webhook.consecutive_failures,
        "lastDeliveryAt": webhook.last_delivery_at.as_ref().map(iso_date),
        "lastStatusCode": webhook.last_status_code,
        "createdById": webhook.created_by_id,
        "createdAt": iso_date(&webhook.created_at),
    })
}

fn with_last_day(webhook: &Model, success: i64, failed: i64, pending: i64) -> Value {
    let mut shown = webhook_as_json(webhook);
    shown["last24h"] = json!({ "success": success, "failed": failed, "pending": pending });
    shown
}

#[derive(Deserialize)]
pub struct WebhookInPath {
    webhook_id: String,
}

/// `POST /outgoing-webhooks/{webhook_id}/test`
pub async fn test(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
) -> Result<Response, Failure> {
    let webhook = find(&engine.db, &member.guild_id, &webhook_id).await?;
    let sent = sending::ping(&engine.db, webhook).await;
    // Too many failures may have turned it off.
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "result": sent? })).into_response())
}

/// `GET /outgoing-webhooks/{webhook_id}/deliveries`
pub async fn read_deliveries(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
    Query(asked): Query<log::Asked>,
) -> Result<Response, Failure> {
    check_admin(&member)?;
    let webhook = find(&engine.db, &member.guild_id, &webhook_id).await?;
    Ok(Json(log::page(&engine.db, &webhook.id, &asked).await?).into_response())
}

#[derive(Deserialize)]
pub struct DeliveryInPath {
    webhook_id: String,
    delivery_id: String,
}

/// `GET /outgoing-webhooks/{webhook_id}/deliveries/{delivery_id}`
pub async fn read_delivery(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(path): Path<DeliveryInPath>,
) -> Result<Response, Failure> {
    check_admin(&member)?;
    let (_, delivery) = find_delivery(&engine.db, &member.guild_id, &path).await?;
    Ok(Json(json!({ "delivery": log::delivery_as_json(&delivery) })).into_response())
}

/// `POST /outgoing-webhooks/{webhook_id}/deliveries/{delivery_id}/redeliver`
pub async fn send_again(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(path): Path<DeliveryInPath>,
) -> Result<Response, Failure> {
    let (webhook, past) = find_delivery(&engine.db, &member.guild_id, &path).await?;
    let sent = sending::send(&engine.db, webhook, past.event, past.payload).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "result": sent? })).into_response())
}

/// The webhook `id` of the server.
async fn find(db: &ADb, guild_id: &str, id: &str) -> Result<Model, Failure> {
    search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.webhook_not_found")))
}

async fn find_delivery(
    db: &ADb,
    guild_id: &str,
    path: &DeliveryInPath,
) -> Result<(Model, delivery::Model), Failure> {
    let webhook = find(db, guild_id, &path.webhook_id).await?;
    let delivery = log::find(db, &webhook.id, &path.delivery_id).await?;
    let missing = || Failure::refused(StatusCode::NOT_FOUND, &t("api.webhook_delivery_not_found"));
    Ok((webhook, delivery.ok_or_else(missing)?))
}

fn check_admin(member: &InGuild) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        Ok(())
    } else {
        let why = t("api.dashboard_admins_only");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

fn invalid(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// Writes in the server's journal. What was done stays done without it.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Webhooks sortants",
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}
