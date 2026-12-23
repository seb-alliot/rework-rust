//! Sending an event to a webhook, signed, and keeping what became of it. The bot
//! sends the events of the servers and tries again those that failed; here, the
//! ones asked for from the dashboard.
use std::{error::Error, iter::successors};

use chrono::TimeDelta;
use reqwest::{Client, header::CONTENT_TYPE, redirect::Policy};
use runique::prelude::serde_json::{Value, json};
use runique::{
    hmac::{Hmac, KeyInit, Mac},
    prelude::*,
    tokio::time::{Instant, timeout_at},
    utils::aliases::ADb,
};
use sea_orm::ActiveValue::Unchanged;

use super::{
    address::{self, OnlyPublic, Unreachable},
    events::{API_VERSION, PING},
};
use crate::{
    common::{
        crypto::{hex, random_text},
        db::now,
        format::iso_date,
        response::Failure,
        secret_box,
        sent_values::cut,
    },
    entities::{outgoing_webhook as webhook, outgoing_webhook_delivery as delivery},
};

/// How many times the bot sends an event before giving up.
pub const MOST_ATTEMPTS: u32 = 8;
/// Failures in a row before a webhook is turned off.
pub const MOST_FAILURES: i32 = 40;
/// The bot tries again after this long; it waits longer each time.
const FIRST_RETRY: TimeDelta = TimeDelta::minutes(1);
/// The bot takes over a delivery still waiting after this long, for one left in
/// the middle.
const LEFT_ALONE: TimeDelta = TimeDelta::minutes(2);
const PATIENCE: Duration = Duration::from_secs(10);
/// What is kept of an answer, in UTF-16 units.
const LONGEST_ANSWER: usize = 1000;
/// Enough bytes for it, whatever the characters.
const MOST_READ: usize = 4 * LONGEST_ANSWER;

pub const SUCCESS: &str = "SUCCESS";
pub const FAILED: &str = "FAILED";
pub const PENDING: &str = "PENDING";

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        // Another address could be anywhere: it isn't followed.
        .redirect(Policy::none())
        .https_only(true)
        // A proxy would find the address itself, unchecked.
        .no_proxy()
        .dns_resolver(OnlyPublic)
        .build()
        .expect("the HTTP client can be built")
});

/// Why an event wasn't delivered.
struct Undelivered {
    why: String,
    /// Trying again would change nothing.
    for_good: bool,
}

impl Undelivered {
    fn for_now(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            for_good: false,
        }
    }

    fn for_good(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            for_good: true,
        }
    }
}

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

async fn attempt(
    db: &ADb,
    webhook: &webhook::Model,
    delivery: delivery::Model,
) -> Result<Value, DbErr> {
    let started_at = Instant::now();
    let answer = post(webhook, &delivery).await;
    let duration = i32::try_from(started_at.elapsed().as_millis()).unwrap_or(i32::MAX);

    let (code, body, for_good) = match answer {
        Ok((code, body)) => (Some(code), body, false),
        Err(Undelivered { why, for_good }) => {
            (None, Some(cut(&why, LONGEST_ANSWER).to_string()), for_good)
        }
    };
    let is_received = code.is_some_and(|code| (200..300).contains(&code));
    let status = if is_received {
        SUCCESS
    } else if for_good {
        FAILED
    } else {
        PENDING
    };
    let now = now();
    delivery::ActiveModel {
        id: Unchanged(delivery.id),
        attempts: Set(delivery.attempts + 1),
        status: Set(status.to_string()),
        response_status: Set(code),
        response_body: Set(body.clone()),
        duration_ms: Set(Some(duration)),
        delivered_at: Set(is_received.then_some(now)),
        next_attempt_at: Set((status == PENDING).then(|| now + FIRST_RETRY)),
        ..Default::default()
    }
    .update(db)
    .await?;
    if webhook.enabled
        && let Err(error) = count(db, &webhook.id, code, is_received).await
    {
        tracing::warn!(%error, webhook_id = webhook.id, "compteurs du webhook non mis à jour");
    }
    Ok(json!({
        "ok": is_received,
        "status": status,
        "responseStatus": code,
        "responseBody": body,
        "durationMs": duration,
    }))
}

/// Sends the request. Gives the status of the answer and how it starts.
async fn post(
    webhook: &webhook::Model,
    delivery: &delivery::Model,
) -> Result<(i32, Option<String>), Undelivered> {
    if !webhook.enabled {
        return Err(Undelivered::for_good(
            "Webhook désactivé : envoi abandonné.",
        ));
    }
    let url = address::checked(&webhook.url)
        .map_err(|_| Undelivered::for_good("Cette adresse n'est plus acceptée."))?;
    let secret = secret_box::open(&webhook.secret).ok_or_else(|| {
        Undelivered::for_now("Secret de signature illisible : régénère-le depuis le dashboard.")
    })?;
    let body = delivery.payload.to_string();
    let event_id = delivery.payload["id"].as_str().unwrap_or(&delivery.id);
    let request = HTTP
        .post(url)
        .header(CONTENT_TYPE, "application/json")
        .header("User-Agent", "Kotbo-Webhooks/1.0")
        .header(
            "Kotbo-Signature",
            signature(&secret, &body, Utc::now().timestamp()),
        )
        .header("Kotbo-Event", &delivery.event)
        .header("Kotbo-Event-Id", event_id)
        .header("Kotbo-Delivery", &delivery.id)
        .header("Kotbo-Api-Version", API_VERSION)
        .body(body);

    let deadline = Instant::now() + PATIENCE;
    let mut answer = match timeout_at(deadline, request.send()).await {
        Ok(answer) => answer.map_err(|error| undelivered(&error))?,
        Err(_) => {
            let seconds = PATIENCE.as_secs();
            return Err(Undelivered::for_now(format!(
                "Pas de réponse en {seconds} s."
            )));
        }
    };
    let code = i32::from(answer.status().as_u16());
    // The status says enough: what is missing of the body doesn't matter.
    let mut read = Vec::new();
    let reading = async {
        while let Ok(Some(chunk)) = answer.chunk().await {
            read.extend_from_slice(&chunk);
            if read.len() >= MOST_READ {
                break;
            }
        }
    };
    let _ = timeout_at(deadline, reading).await;
    Ok((code, start_of(&read)))
}

/// The start of an answer as the database can keep it: PostgreSQL refuses the
/// null character.
fn start_of(answer: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(answer).replace('\0', "");
    let start = cut(&text, LONGEST_ANSWER);
    (!start.is_empty()).then(|| start.to_string())
}

/// What went wrong, without what the HTTP client wraps around it.
fn undelivered(error: &reqwest::Error) -> Undelivered {
    let first: &(dyn Error + 'static) = error;
    let mut why = String::new();
    for cause in successors(Some(first), |&error| error.source()) {
        if let Some(unreachable) = cause.downcast_ref::<Unreachable>() {
            return Undelivered {
                why: unreachable.to_string(),
                // A name not found may be a failure of the moment.
                for_good: matches!(unreachable, Unreachable::Internal),
            };
        }
        why = cause.to_string();
    }
    Undelivered::for_now(why)
}

/// `t=<seconds>,v1=<HMAC-SHA256 of "<seconds>.<body>">`, as Stripe signs: whoever
/// receives an event checks that it is Kotbo's, and recent.
fn signature(secret: &str, body: &str, seconds: i64) -> String {
    let mut signed =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    signed.update(format!("{seconds}.{body}").as_bytes());
    let digest = hex(&signed.finalize().into_bytes());
    format!("t={seconds},v1={digest}")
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
