//! One attempt, and what became of it.
use std::{error::Error, iter::successors};

use runique::{
    aliases::ADb,
    hmac::{Hmac, KeyInit, Mac},
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::ActiveValue::Unchanged,
    tokio::time::{Instant, timeout_at},
};

use super::{FAILED, FIRST_RETRY, PENDING, SUCCESS, count};
use crate::{
    address,
    events::API_VERSION,
    failure_texts::{kept, kept_with},
};
use base_database::db::now;
use base_security::{crypto::hex, secret_box};
use base_web::outside_addresses::{OnlyPublic, Unreachable};
use base_writing::sent_values::cut_text;
use entities_channels::{outgoing_webhook as webhook, outgoing_webhook_delivery as delivery};
use reqwest::{Client, header::CONTENT_TYPE, redirect::Policy};

pub(super) const PATIENCE: Duration = Duration::from_secs(10);

/// What is kept of an answer, in UTF-16 units.
const LONGEST_ANSWER: usize = 1000;

/// Enough bytes for it, whatever the characters.
const MOST_READ: usize = 4 * LONGEST_ANSWER;

pub(super) static HTTP: LazyLock<Client> = LazyLock::new(|| {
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
pub(super) struct Undelivered {
    /// As the database keeps it.
    pub(super) why: String,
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

pub(super) async fn attempt(
    db: &ADb,
    webhook: &webhook::Model,
    delivery: delivery::Model,
) -> Result<Value, DbErr> {
    let started_at = Instant::now();
    let answer = post(webhook, &delivery).await;
    let duration = i32::try_from(started_at.elapsed().as_millis()).unwrap_or(i32::MAX);

    let (code, body, for_good) = match answer {
        Ok((code, body)) => (Some(code), body, false),
        Err(Undelivered { why, for_good }) => (
            None,
            Some(cut_text(&why, LONGEST_ANSWER).to_string()),
            for_good,
        ),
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
        return Err(Undelivered::for_good(kept("api.webhook_failed_disabled")));
    }
    let url = address::checked(&webhook.url)
        .map_err(|_| Undelivered::for_good(kept("api.webhook_failed_address")))?;
    let secret = secret_box::open(&webhook.secret)
        .ok_or_else(|| Undelivered::for_now(kept("api.webhook_failed_secret")))?;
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
            let seconds = PATIENCE.as_secs().to_string();
            let why = kept_with("api.webhook_failed_timeout", &seconds);
            return Err(Undelivered::for_now(why));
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
    let start = cut_text(&text, LONGEST_ANSWER);
    (!start.is_empty()).then(|| start.to_string())
}

/// What went wrong, without what the HTTP client wraps around it.
pub(super) fn undelivered(error: &reqwest::Error) -> Undelivered {
    let first: &(dyn Error + 'static) = error;
    let mut why = String::new();
    for cause in successors(Some(first), |&error| error.source()) {
        if let Some(unreachable) = cause.downcast_ref::<Unreachable>() {
            return match unreachable {
                // It may be a failure of the moment.
                Unreachable::Unknown(host) => {
                    Undelivered::for_now(kept_with("api.webhook_failed_unknown_domain", host))
                }
                Unreachable::Internal => {
                    Undelivered::for_good(kept("api.webhook_failed_internal_domain"))
                }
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
