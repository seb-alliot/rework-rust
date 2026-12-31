//! Sending an event to a webhook, signed, and keeping what became of it. The bot
//! sends the events of the servers and tries again those that failed; here, the
//! ones asked for from the dashboard.
mod attempt;
mod plain;

use runique::chrono::TimeDelta;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{
    events::{API_VERSION, PING},
    failure_texts,
};
use attempt::attempt;
use base_database::db::now;
use base_security::crypto::random_text;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_channels::{outgoing_webhook as webhook, outgoing_webhook_delivery as delivery};
pub use plain::{post_plain, put_plain};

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
            "message": t("api.webhook_test_message"),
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
    let mut sent = sent.map_err(|error| DbErr::Custom(error.to_string()))??;
    // Here and not in the task, which doesn't know the visitor's language.
    if sent["responseStatus"].is_null()
        && let Some(why) = sent["responseBody"].as_str()
    {
        sent["responseBody"] = json!(failure_texts::translated(why));
    }
    Ok(sent)
}

/// Counts the failures in a row, and turns the webhook off when there are too
/// many. The database adds them up: several events may fail at the same time.
async fn count(
    db: &ADb,
    webhook_id: &str,
    code: Option<i32>,
    is_received: bool,
) -> Result<(), DbErr> {
    // Here only: its methods would hide those of columns.
    use sea_query::{CaseStatement, ExprTrait};

    let mut changed = webhook::Entity::update_many().set(webhook::ActiveModel {
        last_delivery_at: Set(Some(now())),
        last_status_code: Set(code),
        updated_at: Set(now()),
        ..Default::default()
    });
    if is_received {
        changed = changed.col_expr(webhook::Column::ConsecutiveFailures, Expr::value(0));
    } else {
        let failures = || Expr::col(webhook::Column::ConsecutiveFailures).add(1);
        // One already off keeps why it is.
        let is_too_many = || {
            let enabled = Expr::col(webhook::Column::Enabled);
            enabled.eq(true).and(failures().gte(MOST_FAILURES))
        };
        let why = failure_texts::kept_with("api.webhook_cut", &MOST_FAILURES.to_string());
        let enabled: Expr = CaseStatement::new()
            .case(is_too_many(), false)
            .finally(Expr::col(webhook::Column::Enabled))
            .into();
        let reason: Expr = CaseStatement::new()
            .case(is_too_many(), why)
            .finally(Expr::col(webhook::Column::DisabledReason))
            .into();
        changed = changed
            .col_expr(webhook::Column::ConsecutiveFailures, failures())
            .col_expr(webhook::Column::Enabled, enabled)
            .col_expr(webhook::Column::DisabledReason, reason);
    }
    changed
        .filter(ColumnTrait::eq(&webhook::Column::Id, webhook_id))
        .exec(db)
        .await?;
    Ok(())
}
