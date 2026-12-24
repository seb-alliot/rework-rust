//! What our own routes answer, read by the pages that show it: a route is a
//! function, which a page calls without a request. It checks the module and the
//! rights by itself, as it does for the browser.
use std::{any::type_name, time::Duration};

use runique::{
    axum::{body::to_bytes, http::Uri},
    prelude::{
        serde_json::{Value, from_slice, from_value, json},
        *,
    },
    serde::de::DeserializeOwned,
};

use super::refusal_texts;
use crate::dashboard::shared::page::member_visit::Visit;
use base::{bot::relay::Refusal, common::web::response::Failure};
use guild_state as state;

/// The largest answer a page reads.
const LARGEST_ANSWER: usize = 32 * 1024 * 1024;
/// Some of them ask Discord: what takes longer is shown as unavailable.
const PATIENCE: Duration = Duration::from_secs(4);
/// For what a page can't do without and that takes its time.
const LONG_PATIENCE: Duration = Duration::from_secs(30);

/// Why a route refused, as it says it.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Refused {
    code: Option<String>,
    error: Option<String>,
    message: Option<String>,
    params: Option<Value>,
}

/// What `answer`, the call of a route, gives; `None` when it refuses, fails or takes
/// too long.
///
/// The call of a route is a large future. These readers put it on the heap as
/// they receive it, and aren't `async` themselves so that it isn't copied into
/// one more: each layer it went through by value kept its own copy on the
/// stack of the page, which overflowed the 2 MiB of a worker thread.
pub fn read_answer<T: DeserializeOwned>(
    answer: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Option<T>> {
    let answer = Box::pin(answer);
    async move { read_within(PATIENCE, answer).await.ok() }
}

/// The same for a page that has nothing to show without it: thirty seconds.
pub fn read_long_answer<T: DeserializeOwned>(
    answer: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Option<T>> {
    let answer = Box::pin(answer);
    async move { read_within(LONG_PATIENCE, answer).await.ok() }
}

/// The same as `read_long_answer` for a page that shows why it has nothing: the
/// error is what to tell the member.
pub fn read_long_answer_or_say<T: DeserializeOwned>(
    answer: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Result<T, String>> {
    let answer = Box::pin(answer);
    async move {
        read_within(LONG_PATIENCE, answer).await.map_err(|refusal| {
            if refusal.status == StatusCode::GATEWAY_TIMEOUT {
                refusal_texts::too_long()
            } else {
                refusal_texts::refusal_text(refusal)
            }
        })
    }
}

/// What `/state` gives the member of the settings of their server.
pub async fn read_state<T: DeserializeOwned>(visit: &Visit) -> Option<T> {
    read_answer(async {
        let everything = query_in("/state")?;
        let state = state::state(visit.engine(), visit.member.clone(), everything);
        Ok::<_, Failure>(state.await)
    })
    .await
}

/// The same for a page that tells the refusals apart: 504 for what takes too long,
/// 502 for what isn't what the page reads.
pub fn read_answer_or_why<T: DeserializeOwned>(
    answer: impl Future<Output = impl IntoResponse>,
) -> impl Future<Output = Result<T, Refusal>> {
    let answer = Box::pin(answer);
    async move { read_within(PATIENCE, answer).await }
}

async fn read_within<T: DeserializeOwned>(
    patience: Duration,
    answer: impl Future<Output = impl IntoResponse>,
) -> Result<T, Refusal> {
    let read = type_name::<T>();
    let Ok(answer) = tokio::time::timeout(patience, answer).await else {
        tracing::warn!(read, "réponse trop longue pour une page");
        return Err(StatusCode::GATEWAY_TIMEOUT.into());
    };
    let answer = answer.into_response();
    let status = answer.status();
    let body = to_bytes(answer.into_body(), LARGEST_ANSWER).await;
    if !status.is_success() {
        // A section closed to the member isn't a failure.
        if status != StatusCode::FORBIDDEN {
            tracing::warn!(%status, read, "refus d'une route lue par une page");
        }
        let refused = body
            .ok()
            .and_then(|body| from_slice::<Refused>(&body).ok())
            .unwrap_or_default();
        return Err(Refusal {
            status,
            code: refused.code,
            message: refused.error.or(refused.message),
            params: refused.params,
        });
    }
    body.ok()
        .and_then(|body| {
            from_slice(&body)
                .inspect_err(
                    |cause| tracing::warn!(%cause, read, "réponse illisible pour une page"),
                )
                .ok()
        })
        .ok_or_else(|| StatusCode::BAD_GATEWAY.into())
}

/// What a route reads after the `?` of `address`.
pub fn query_in<T: DeserializeOwned>(address: &str) -> Result<Query<T>, Failure> {
    address
        .parse::<Uri>()
        .ok()
        .and_then(|address| Query::try_from_uri(&address).ok())
        .ok_or_else(|| Failure::Refused(StatusCode::BAD_REQUEST, Value::Null))
}

/// What a route reads as `{name}` in its address.
pub fn path_with<T: DeserializeOwned>(name: &str, value: &str) -> Result<Path<T>, Failure> {
    path_of(json!({ name: value }))
}

/// The same for an address that names several things.
pub fn path_of<T: DeserializeOwned>(named: Value) -> Result<Path<T>, Failure> {
    Ok(Path(from_value(named)?))
}
