//! Asking Stripe. Without `STRIPE_SECRET_KEY` nothing is sold here, and nobody is asked.
pub mod objects;

use std::{fmt, time::Duration};

use reqwest::{Client, Method, Url};
use runique::prelude::{tokio::time::sleep, *};
use serde::de::DeserializeOwned;

use base_settings::text;

const API: &str = "https://api.stripe.com/v1";
/// The version whose objects are read here, the one the bot's own library asks for.
const VERSION: &str = "2026-08-26.dahlia";

const LONGEST_WAIT: Duration = Duration::from_secs(20);
const RETRIES: u32 = 2;
const PAUSE: Duration = Duration::from_millis(500);

static KEY: LazyLock<Option<String>> = LazyLock::new(|| {
    let key = text("STRIPE_SECRET_KEY").map(|key| key.trim().to_string());
    if key.is_none() {
        tracing::info!("STRIPE_SECRET_KEY absente : facturation désactivée");
    }
    key
});

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(LONGEST_WAIT)
        .build()
        .expect("the HTTP client can be built")
});

/// Whether this instance sells anything.
pub fn is_configured() -> bool {
    KEY.is_some()
}

#[derive(Debug)]
pub enum StripeError {
    NotConfigured,
    /// The status and why, as Stripe says it.
    Refused(StatusCode, String),
    Unavailable(String),
}

impl fmt::Display for StripeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConfigured => f.write_str("Facturation Stripe non configurée."),
            Self::Refused(status, why) => write!(f, "Stripe a refusé ({status}) : {why}"),
            Self::Unavailable(why) => write!(f, "Stripe injoignable : {why}"),
        }
    }
}

impl std::error::Error for StripeError {}

impl From<reqwest::Error> for StripeError {
    fn from(error: reqwest::Error) -> Self {
        Self::Unavailable(error.without_url().to_string())
    }
}

/// What is sent to Stripe: `metadata[guildId]` names a field inside another.
type Fields<'a> = [(&'a str, &'a str)];

/// The object at `path`, with the parts of `expanded` in full.
pub async fn read<T: DeserializeOwned>(path: &str, expanded: &[&str]) -> Result<T, StripeError> {
    let expanded: Vec<(&str, &str)> = expanded.iter().map(|part| ("expand[]", *part)).collect();
    ask(Method::GET, path, &expanded).await
}

pub async fn write<T: DeserializeOwned>(path: &str, fields: &Fields<'_>) -> Result<T, StripeError> {
    ask(Method::POST, path, fields).await
}

async fn ask<T: DeserializeOwned>(
    method: Method,
    path: &str,
    fields: &Fields<'_>,
) -> Result<T, StripeError> {
    let key = KEY.as_deref().ok_or(StripeError::NotConfigured)?;
    let is_read = method == Method::GET;
    let asked = if is_read { fields } else { &[] };
    let address = Url::parse_with_params(&format!("{API}{path}"), asked)
        .map_err(|error| StripeError::Unavailable(error.to_string()))?;
    // The same for each try: Stripe does once what is sent again.
    let once = Uuid::new_v4().to_string();
    let mut tries = 0;
    loop {
        let request = HTTP
            .request(method.clone(), address.clone())
            .bearer_auth(key)
            .header("Stripe-Version", VERSION);
        let request = if is_read {
            request
        } else {
            request.header("Idempotency-Key", &once).form(fields)
        };
        let answer = request.send().await;
        let may_retry = match &answer {
            Ok(answer) => {
                let status = answer.status();
                status.is_server_error()
                    || matches!(status, StatusCode::CONFLICT | StatusCode::TOO_MANY_REQUESTS)
            }
            Err(_) => true,
        };
        if may_retry && tries < RETRIES {
            tries += 1;
            sleep(PAUSE * tries).await;
            continue;
        }
        let answer = answer?;
        let status = answer.status();
        if status.is_success() {
            return Ok(answer.json().await?);
        }
        let said: Refusal = answer.json().await.unwrap_or_default();
        return Err(StripeError::Refused(status, said.error.message));
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Refusal {
    error: Said,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    message: String,
}
