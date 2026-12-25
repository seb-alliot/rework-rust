//! Sending an event to a webhook, signed, and keeping what became of it. The bot
//! sends the events of the servers and tries again those that failed; here, the
//! ones asked for from the dashboard.
mod attempt;

use chrono::TimeDelta;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::events::{API_VERSION, PING};
use attempt::attempt;
use base_database::db::now;
use base_security::crypto::random_text;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_channels::{outgoing_webhook as webhook, outgoing_webhook_delivery as delivery};

/// How many times the bot sends an event before giving up.
pub const MOST_ATTEMPTS: u32 = 8;

/// Failures in a row before a webhook is turned off.
pub const MOST_FAILURES: i32 = 40;

/// The bot tries again after this long; it waits longer each time.
const FIRST_RETRY: TimeDelta = TimeDelta::minutes(1);

/// The bot takes over a delivery still waiting after this long, for one left in
/// the middle.
const LEFT_ALONE: TimeDelta = TimeDelta::minutes(2);

pub const SUCCESS: &str = "SUCCESS";

pub const FAILED: &str = "FAILED";

pub const PENDING: &str = "PENDING";

/// Sends the test event, and gives what became of it.
pub async fn ping(db: &ADb, webhook: webhook::Model) -> Result<Value, Failure> {
    let Some(id) = random_text::<12>() else {
        return Err(Failure::Db(DbErr::Custom("aléa indisponible".to_string())));
    };
    let payload = json!({
        "id": format!("evt_{id}"),
        "type": PING,
        "apiVersion": API_VERSION,
        "createdAt": iso_date(&now()),
        "guildId": webhook.guild_id,
        "data": {
            "message": "Ceci est un envoi de test depuis le dashboard Kotbo.",
            "webhookId": webhook.id,
        },
    });
    send(db, webhook, PING.to_string(), payload).await
}

/// Sends an event, a past one with the identifier it had: whoever receives it
/// can tell it is the same.
pub async fn send(
    db: &ADb,
    webhook: webhook::Model,
    event: String,
    payload: Value,
) -> Result<Value, Failure> {
    let delivery = delivery::ActiveModel {
        webhook_id: Set(webhook.id.clone()),
        guild_id: Set(webhook.guild_id.clone()),
        event: Set(event),
        payload: Set(payload),
        next_attempt_at: Set(Some(now() + LEFT_ALONE)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    // Aside, for the result to be kept even if the member leaves the page: the
    // bot would send the event a second time.
    let db = db.clone();
    let sent = tokio::spawn(async move { attempt(&db, &webhook, delivery).await }).await;
    let sent = sent.map_err(|error| DbErr::Custom(error.to_string()))?;
    Ok(sent?)
}

/// Counts the failures in a row, and turns the webhook off when there are too
/// many. The database adds them up: several events may fail at the same time.
async fn count(
    db: &ADb,
    webhook_id: &str,
    code: Option<i32>,
    is_received: bool,
) -> Result<(), DbErr> {
    let failures = if is_received {
        Expr::value(0)
    } else {
        // Here only: its methods would hide those of columns.
        use sea_query::ExprTrait;
        Expr::col(webhook::Column::ConsecutiveFailures).add(1)
    };
    webhook::Entity::update_many()
        .set(webhook::ActiveModel {
            last_delivery_at: Set(Some(now())),
            last_status_code: Set(code),
            updated_at: Set(now()),
            ..Default::default()
        })
        .col_expr(webhook::Column::ConsecutiveFailures, failures)
        .filter(webhook::Column::Id.eq(webhook_id))
        .exec(db)
        .await?;
    if is_received {
        return Ok(());
    }
    webhook::Entity::update_many()
        .set(webhook::ActiveModel {
            enabled: Set(false),
            disabled_reason: Set(Some(format!(
                "Coupé automatiquement après {MOST_FAILURES} échecs d'affilée."
            ))),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(webhook::Column::Id.eq(webhook_id))
        .filter(webhook::Column::Enabled.eq(true))
        .filter(webhook::Column::ConsecutiveFailures.gte(MOST_FAILURES))
        .exec(db)
        .await?;
    Ok(())
}
