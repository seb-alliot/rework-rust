//! Asking Discord, at its pace.
use std::{sync::LazyLock, time::Duration};

use reqwest::{Client, Method, RequestBuilder, Response};
use runique::{
    axum::http::{
        StatusCode,
        header::{CONTENT_LENGTH, CONTENT_TYPE, RETRY_AFTER},
    },
    prelude::{Deserialize, Serialize, serde_json::Value},
    serde::de::DeserializeOwned,
    tokio::time::sleep,
};

use super::{addresses, attached_files::Form, pace};
use crate::{DiscordError, Refusal};
use base_settings::SETTINGS;
use base_writing::sent_values::cut_text;

const API: &str = "https://discord.com/api/v10";

/// Discord refuses a longer reason.
const LONGEST_REASON: usize = 512;

/// Files take longer to send than a question.
const LONGEST_UPLOAD: Duration = Duration::from_secs(60);

const SHORTEST_WAIT: Duration = Duration::from_millis(500);

/// How long Discord may make us wait, and how many times.
struct Patience {
    retries: u32,
    longest: Duration,
    /// Tries again even when Discord asks to wait longer.
    insists: bool,
}

/// Someone waits for the answer.
const READING: Patience = Patience {
    retries: 2,
    longest: Duration::from_secs(3),
    insists: false,
};

/// Giving up would leave a server half changed.
const CHANGING: Patience = Patience {
    retries: 5,
    longest: Duration::from_secs(60),
    insists: true,
};

pub static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .expect("the HTTP client can be built")
});

static BOT_AUTHORIZATION: LazyLock<String> =
    LazyLock::new(|| format!("Bot {}", SETTINGS.discord_token));

fn as_the_bot() -> Option<&'static str> {
    Some(BOT_AUTHORIZATION.as_str())
}

/// A request at `path`, which holds nothing but names and identifiers.
fn asked(method: Method, path: &str) -> Result<RequestBuilder, DiscordError> {
    let path = addresses::checked(path)?;
    Ok(HTTP.request(method, format!("{API}{path}")))
}

/// Writes the `reason` in the server's own journal, unless it is empty.
fn with_reason(request: RequestBuilder, reason: &str) -> RequestBuilder {
    if reason.is_empty() {
        return request;
    }
    let reason = runique::urlencoding::encode(cut_text(reason, LONGEST_REASON));
    request.header("x-audit-log-reason", reason.as_ref())
}

/// What Discord tells the holder of `authorization` at `path`.
pub async fn get<T: DeserializeOwned>(path: &str, authorization: &str) -> Result<T, DiscordError> {
    let request = asked(Method::GET, path)?;
    read(send(request, Some(authorization), READING).await?).await
}

/// What Discord tells the bot at `path`, asked at the pace Discord sets.
pub async fn as_bot<T: DeserializeOwned>(path: &str) -> Result<T, DiscordError> {
    pace::wait_turn(path, READING.longest).await?;
    let request = asked(Method::GET, path)?;
    let response = send(request, as_the_bot(), READING).await?;
    pace::learn(path, &response);
    read(response).await
}

/// Changes something on Discord as the bot. The server's own journal keeps the
/// `reason`.
pub async fn change<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: &B,
    reason: &str,
) -> Result<Response, DiscordError> {
    Ok(change_or_why(method, path, body, reason).await?)
}

/// [`change`], with the reason Discord gives for a refusal.
pub async fn change_or_why<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: &B,
    reason: &str,
) -> Result<Response, Refusal> {
    let request = with_reason(asked(method, path)?, reason).json(body);
    accepted_or_why(send(request, as_the_bot(), CHANGING).await?).await
}

/// [`change_or_why`] as the holder of `authorization`: another bot than ours.
pub(crate) async fn change_as<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: &B,
    authorization: &str,
) -> Result<Response, Refusal> {
    let request = asked(method, path)?.json(body);
    accepted_or_why(send(request, Some(authorization), CHANGING).await?).await
}

/// Changes what the address alone says: a role given, a message pinned.
pub async fn change_at(method: Method, path: &str, reason: &str) -> Result<(), Refusal> {
    let request = with_reason(asked(method, path)?, reason).header(CONTENT_LENGTH, "0");
    accepted_or_why(send(request, as_the_bot(), CHANGING).await?).await?;
    Ok(())
}

/// [`change_or_why`] with files.
pub(crate) async fn change_with_files(
    method: Method,
    path: &str,
    form: Form,
    reason: &str,
) -> Result<Response, Refusal> {
    let request = with_reason(filled(asked(method, path)?, form), reason);
    accepted_or_why(send(request, as_the_bot(), CHANGING).await?).await
}

/// Changes something at an address that holds its own secret, a webhook's: the
/// bot doesn't show who it is.
pub(crate) async fn change_by_secret<B: Serialize + ?Sized>(
    method: Method,
    path: &str,
    body: &B,
) -> Result<Response, Refusal> {
    let request = asked(method, path)?.json(body);
    accepted_or_why(send(request, None, CHANGING).await?).await
}

/// [`change_by_secret`] with files.
pub(crate) async fn change_by_secret_with_files(
    method: Method,
    path: &str,
    form: Form,
) -> Result<Response, Refusal> {
    let request = filled(asked(method, path)?, form);
    accepted_or_why(send(request, None, CHANGING).await?).await
}

/// Removes something at an address that holds its own secret.
pub(crate) async fn remove_by_secret(path: &str, reason: &str) -> Result<(), DiscordError> {
    let request = with_reason(asked(Method::DELETE, path)?, reason);
    accepted(send(request, None, CHANGING).await?)?;
    Ok(())
}

/// Removes something from Discord as the bot, with the `reason` for the server's
/// journal.
pub async fn remove(path: &str, reason: &str) -> Result<(), DiscordError> {
    Ok(remove_or_why(path, reason).await?)
}

/// [`remove`], with the reason Discord gives for a refusal.
pub async fn remove_or_why(path: &str, reason: &str) -> Result<(), Refusal> {
    let request = with_reason(asked(Method::DELETE, path)?, reason);
    accepted_or_why(send(request, as_the_bot(), CHANGING).await?).await?;
    Ok(())
}

/// [`remove`] as the holder of `authorization`.
pub(crate) async fn remove_as(path: &str, authorization: &str) -> Result<(), DiscordError> {
    let request = asked(Method::DELETE, path)?;
    accepted(send(request, Some(authorization), CHANGING).await?)?;
    Ok(())
}

/// [`change_or_why`] in the version of the API the widgets of the members are in.
pub(crate) async fn change_widget<B: Serialize + ?Sized>(
    path: &str,
    body: &B,
) -> Result<(), Refusal> {
    const API: &str = "https://discord.com/api/v9";

    let path = addresses::checked(path)?;
    let request = HTTP.patch(format!("{API}{path}")).json(body);
    accepted_or_why(send(request, as_the_bot(), CHANGING).await?).await?;
    Ok(())
}

fn filled(request: RequestBuilder, form: Form) -> RequestBuilder {
    request
        .timeout(LONGEST_UPLOAD)
        .header(CONTENT_TYPE, form.kind())
        .body(form.into_body())
}

pub fn bot_authorization() -> String {
    BOT_AUTHORIZATION.clone()
}

/// The JSON Discord answered with.
pub async fn read<T: DeserializeOwned>(response: Response) -> Result<T, DiscordError> {
    Ok(accepted(response)?.json().await?)
}

fn accepted(response: Response) -> Result<Response, DiscordError> {
    check(response.status())?;
    Ok(response)
}

async fn accepted_or_why(response: Response) -> Result<Response, Refusal> {
    #[derive(Default, Deserialize)]
    struct Why {
        code: Option<u32>,
        message: Option<String>,
        errors: Option<Box<Value>>,
    }

    let Err(error) = check(response.status()) else {
        return Ok(response);
    };
    let why = response.json::<Why>().await.unwrap_or_default();
    Err(Refusal {
        error,
        code: why.code,
        said: why.message,
        details: why.errors,
    })
}

fn check(status: StatusCode) -> Result<(), DiscordError> {
    if status.is_success() {
        return Ok(());
    }
    // 429: too many requests, which is no answer about this one.
    if status.is_client_error() && status.as_u16() != 429 {
        Err(DiscordError::Refused(status.as_u16()))
    } else {
        Err(DiscordError::Unavailable(status.to_string()))
    }
}

/// Sends a request, again when Discord asks to slow down.
async fn send(
    request: RequestBuilder,
    authorization: Option<&str>,
    patience: Patience,
) -> Result<Response, DiscordError> {
    let request = match authorization {
        Some(authorization) => request.header("authorization", authorization),
        None => request,
    };
    let mut retries = 0;
    loop {
        let attempt = request
            .try_clone()
            .ok_or_else(|| DiscordError::Unavailable("requête non répétable".to_string()))?;
        let response = attempt.send().await?;
        if response.status() != StatusCode::TOO_MANY_REQUESTS || retries == patience.retries {
            return Ok(response);
        }
        let wait = pace::seconds(response.headers(), RETRY_AFTER.as_str());
        let wait = wait.unwrap_or(Duration::from_secs(1));
        // Asked again before then, Discord would refuse again.
        if wait > patience.longest && !patience.insists {
            return Ok(response);
        }
        retries += 1;
        sleep(wait.clamp(SHORTEST_WAIT, patience.longest)).await;
    }
}
