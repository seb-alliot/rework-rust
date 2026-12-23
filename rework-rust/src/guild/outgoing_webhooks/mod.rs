//! `/api/dashboard/guilds/{guild_id}/outgoing-webhooks`: where the events of the
//! server are sent. For administrators only, even to read: it tells where the
//! members' data goes, and the log holds this data.
mod address;
mod events;
pub mod log;
mod sending;

use chrono::TimeDelta;
use reqwest::Url;
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{access::InGuild, journal};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        crypto::random_text,
        db::now,
        format::iso_date,
        request::JsonBody,
        response::Failure,
        secret_box,
        sent_values::{cut, text},
    },
    entities::{
        guild,
        outgoing_webhook::{ActiveModel, Column, Entity, Model},
        outgoing_webhook_delivery as delivery,
    },
};

pub use self::sending::MOST_FAILURES;

const MOST_WEBHOOKS: u64 = 10;
/// In UTF-16 units.
pub const LONGEST_NAME: usize = 60;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    check_admin(&member)?;
    Ok(Json(all(&engine.db, &member.guild_id).await?).into_response())
}

/// The webhooks of the server and what the form of one offers.
pub async fn all(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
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
fn shown(webhook: &Model) -> Value {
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
    let mut shown = shown(webhook);
    shown["last24h"] = json!({ "success": success, "failed": failed, "pending": pending });
    shown
}

/// `POST /outgoing-webhooks`. The answer holds the secret.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let added = add(&engine.db, &member, &body).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let (webhook, secret) = added?;
    let events = webhook.events.as_deref().unwrap_or_default().join(", ");
    let details = format!(
        "« {} » vers {} ({events}).",
        webhook.name,
        host_of(&webhook.url)
    );
    note(&engine.db, &member, "Création webhook sortant", &details).await;
    let answer = json!({ "webhook": with_last_day(&webhook, 0, 0, 0), "secret": secret });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

async fn add(db: &ADb, member: &InGuild, body: &Value) -> Result<(Model, String), Failure> {
    let name = name_in(body)?;
    let events = events_in(body)?;
    let url = url_in(body)?;
    let guild_id = member.guild_id.as_str();
    let (secret, sealed) = new_secret()?;

    let transaction = db.begin().await?;
    // The server is held meanwhile: two requests at once could pass the limit.
    guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let count = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .count(&transaction)
        .await?;
    if count >= MOST_WEBHOOKS {
        let why = tf("api.webhook_limit", &[MOST_WEBHOOKS]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let webhook = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        name: Set(name),
        url: Set(url),
        events: Set(Some(events)),
        secret: Set(sealed),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    Ok((webhook, secret))
}

#[derive(Deserialize)]
pub struct WebhookInPath {
    webhook_id: String,
}

/// `PATCH /outgoing-webhooks/{webhook_id}`: changes the fields sent.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let changed = change_sent(&engine.db, &member.guild_id, &webhook_id, &body).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let (webhook, fields) = changed?;
    let fields = if fields.is_empty() {
        "aucun changement".to_string()
    } else {
        fields.join(", ")
    };
    let details = format!("« {} » : {fields}.", webhook.name);
    note(
        &engine.db,
        &member,
        "Modification webhook sortant",
        &details,
    )
    .await;
    Ok(Json(json!({ "webhook": shown(&webhook) })).into_response())
}

/// Gives the webhook as it is now, with the names of the fields changed.
async fn change_sent(
    db: &ADb,
    guild_id: &str,
    id: &str,
    body: &Value,
) -> Result<(Model, Vec<&'static str>), Failure> {
    let saved = find(db, guild_id, id).await?;
    let mut changes = ActiveModel {
        id: Unchanged(saved.id.clone()),
        ..Default::default()
    };
    let mut fields = Vec::new();
    if body.get("name").is_some() {
        changes.name = Set(name_in(body)?);
        fields.push("name");
    }
    if body.get("url").is_some() {
        changes.url = Set(url_in(body)?);
        fields.push("url");
    }
    if body.get("events").is_some() {
        changes.events = Set(Some(events_in(body)?));
        fields.push("events");
    }
    if let Some(enabled) = body.get("enabled").and_then(Value::as_bool) {
        changes.enabled = Set(enabled);
        fields.push("enabled");
        if enabled {
            // Its next failure would turn it off again at once.
            changes.consecutive_failures = Set(0);
            changes.disabled_reason = Set(None);
        }
    }
    if fields.is_empty() {
        return Ok((saved, fields));
    }
    Ok((changes.update(db).await?, fields))
}

/// `DELETE /outgoing-webhooks/{webhook_id}`, with the log of its deliveries.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
) -> Result<Response, Failure> {
    let webhook = find(&engine.db, &member.guild_id, &webhook_id).await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(webhook.id.as_str()))
        .exec(&engine.db)
        .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    removed?;
    let details = format!("« {} » vers {}.", webhook.name, host_of(&webhook.url));
    note(&engine.db, &member, "Suppression webhook sortant", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `GET /outgoing-webhooks/{webhook_id}/secret`
pub async fn read_secret(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
) -> Result<Response, Failure> {
    let secret = reveal(&engine.db, &member, &webhook_id).await?;
    Ok(Json(json!({ "secret": secret })).into_response())
}

/// The secret of a webhook. The journal keeps who saw it.
pub async fn reveal(db: &ADb, member: &InGuild, id: &str) -> Result<String, Failure> {
    check_admin(member)?;
    let webhook = find(db, &member.guild_id, id).await?;
    let Some(secret) = secret_box::open(&webhook.secret) else {
        return Err(if secret_box::is_available() {
            Failure::refused(StatusCode::CONFLICT, &t("api.webhook_secret_unreadable"))
        } else {
            no_encryption()
        });
    };
    let details = format!("« {} ».", webhook.name);
    note(db, member, "Affichage secret webhook sortant", &details).await;
    Ok(secret)
}

/// `POST /outgoing-webhooks/{webhook_id}/rotate-secret`
pub async fn rotate_secret(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WebhookInPath { webhook_id }): Path<WebhookInPath>,
) -> Result<Response, Failure> {
    let webhook = find(&engine.db, &member.guild_id, &webhook_id).await?;
    let (secret, sealed) = new_secret()?;
    let changed = ActiveModel {
        id: Unchanged(webhook.id),
        secret: Set(sealed),
        ..Default::default()
    }
    .update(&engine.db)
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    changed?;
    let details = format!("« {} ».", webhook.name);
    note(
        &engine.db,
        &member,
        "Rotation secret webhook sortant",
        &details,
    )
    .await;
    Ok(Json(json!({ "secret": secret })).into_response())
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
    Ok(Json(json!({ "delivery": log::shown(&delivery) })).into_response())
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

fn name_in(body: &Value) -> Result<String, Failure> {
    let name = cut(text(body.get("name")), LONGEST_NAME);
    if name.is_empty() {
        return Err(invalid("api.webhook_name_missing"));
    }
    Ok(name.to_string())
}

fn events_in(body: &Value) -> Result<Vec<String>, Failure> {
    let events = events::chosen(body.get("events"));
    if events.is_empty() {
        return Err(invalid("api.webhook_events_missing"));
    }
    Ok(events)
}

fn url_in(body: &Value) -> Result<String, Failure> {
    address::checked(text(body.get("url")))
        .map(String::from)
        .map_err(invalid)
}

/// A new secret, and the same encrypted for the database.
fn new_secret() -> Result<(String, String), Failure> {
    let random = random_text::<24>().ok_or_else(no_encryption)?;
    let secret = format!("whsec_{random}");
    let sealed = secret_box::seal(&secret).ok_or_else(no_encryption)?;
    Ok((secret, sealed))
}

fn no_encryption() -> Failure {
    Failure::refused(
        StatusCode::SERVICE_UNAVAILABLE,
        &t("api.encryption_unavailable"),
    )
}

fn invalid(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

fn host_of(url: &str) -> String {
    let url = Url::parse(url).ok();
    let host = url.as_ref().and_then(Url::host_str);
    host.unwrap_or("?").to_string()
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
