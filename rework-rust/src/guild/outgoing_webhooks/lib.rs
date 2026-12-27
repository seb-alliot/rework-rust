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
mod shown_webhook;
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
use entities_channels::{
    outgoing_webhook::{Column, Entity, Model},
    outgoing_webhook_delivery as delivery,
};
use guild_core::{access::InGuild, journal};
use secret::read_secret;
use webhook_writes::MOST_WEBHOOKS;

pub use self::sending::MOST_FAILURES;
pub use routes::routes;
pub use secret::{reveal, rotate_secret};
pub use shown_webhook::{LastDay, Limits, ListedWebhook, ShownWebhook, WebhooksAnswer};
pub use webhook_writes::{change, create, remove};

/// In UTF-16 units.
pub const LONGEST_NAME: usize = 60;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    check_admin(&member)?;
    Ok(Json(listed(&engine.db, &member.guild_id).await?).into_response())
}

/// `listed`, for a page that reads it as JSON.
pub async fn all_webhooks(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
    Ok(json!(listed(db, guild_id).await?))
}

/// The webhooks of the server and what the form of one offers.
pub async fn listed(db: &ADb, guild_id: &str) -> Result<WebhooksAnswer, DbErr> {
    let webhooks = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .order_by_asc(Column::CreatedAt)
        .into_partial_model::<ShownWebhook>()
        .all(db);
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
    Ok(WebhooksAnswer {
        webhooks: webhooks
            .into_iter()
            .map(|webhook| ListedWebhook {
                last24h: LastDay::of(&webhook.id, &last_day),
                webhook,
            })
            .collect(),
        catalog: &events::CATALOG,
        limits: Limits {
            max_webhooks: MOST_WEBHOOKS,
            max_attempts: sending::MOST_ATTEMPTS,
            retention_days: log::KEPT_DAYS,
        },
        api_version: events::API_VERSION,
        ping_event: events::PING,
    })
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
    let db = &engine.db;
    let known = Entity::find()
        .filter(Column::Id.eq(webhook_id.as_str()))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .count(db);
    let (known, page) = tokio::try_join!(known, log::listed(db, &webhook_id, &asked))?;
    if known == 0 {
        return Err(not_found());
    }
    Ok(Json(page).into_response())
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
    Ok(Json(json!({ "delivery": log::ShownDelivery::of(&delivery) })).into_response())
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
        .ok_or_else(not_found)
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.webhook_not_found"))
}

async fn find_delivery(
    db: &ADb,
    guild_id: &str,
    path: &DeliveryInPath,
) -> Result<(Model, delivery::Model), Failure> {
    let (webhook, delivery) = tokio::join!(
        find(db, guild_id, &path.webhook_id),
        log::find(db, &path.webhook_id, &path.delivery_id),
    );
    let (webhook, delivery) = (webhook?, delivery?);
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
