//! Handing requests over to the TypeScript bot.
use runique::prelude::serde_json::Value;
use runique::{
    axum::{
        body::{Body, to_bytes},
        http::{self, header, request::Parts},
    },
    prelude::*,
    serde::de::DeserializeOwned,
    subprocess::Upstream,
};

use super::{presence, visitor_session};

/// Port the TypeScript bot's API listens on (its `DASHBOARD_API_PORT`).
pub const BOT_API_PORT: u16 = 8787;

/// The TypeScript bot, started by `startup::bot` or on its own: it answers the
/// routes not rewritten in Rust yet.
static BOT: LazyLock<Upstream> = LazyLock::new(|| {
    HEADERS
        .iter()
        .try_fold(Upstream::local(BOT_API_PORT), |bot, name| {
            bot.accept_header(name)
        })
        .expect("these headers can be forwarded")
        .timeout(LONGEST_ANSWER)
        // The bot checks their origin and their session itself.
        .websockets()
});

/// The keys and signatures the bot checks itself, and those of the MCP protocol.
const HEADERS: [&str; 8] = [
    "x-kotbo-api-key",
    "x-api-key",
    "stripe-signature",
    "x-inbound-secret",
    "mcp-session-id",
    "mcp-protocol-version",
    // Set by `frontend` for the websites.
    "x-kotbo-site-host",
    "x-kotbo-site-proxy-secret",
];

/// Setting a server up creates its channels one by one, at Discord's pace.
const LONGEST_ANSWER: Duration = Duration::from_secs(120);

/// Called by other services, which can't have our CSRF token: the bot checks
/// their signature or their key, never a cookie.
pub const CALLED_BY_SERVICES: [&str; 7] = [
    "/api/billing/webhook",
    "/api/mcp",
    "/api/mcp/{*path}",
    "/api/mcp-direct/{*path}",
    "/api/site-votes/webhook/{vote_site_id}",
    "/api/public/tickets/{guild_id}/inbound-email",
    "/api/dashboard/guilds/{guild_id}/recruitment/candidatures",
];

/// The clicks on a website's « Join »: sent by the browser while it leaves the
/// page, which can carry no header. Only counted, whoever is signed in.
pub const COUNTED_CLICKS: &str = "/api/site/{site_id}/join";

/// What a request the bot didn't answer is refused with.
const UNREACHABLE: &str = "bot_unreachable";

/// Hands the request over to the TypeScript bot. When it doesn't answer, the refusal
/// says so, as those of the bot do.
pub async fn forward_to_bot(request: http::Request<Body>) -> Response {
    let answer = hand_over(request).await;
    if !is_unanswered(&answer) {
        return answer;
    }
    let why = serde_json::json!({ "error": presence::why_refused(), "code": UNREACHABLE });
    (answer.status(), Json(why)).into_response()
}

async fn hand_over(mut request: http::Request<Body>) -> Response {
    visitor_session::show_to_bot(&mut request).await;
    let waiting = presence::Waiting::new();
    let answer = BOT.forward(request).await;
    waiting.end();
    if is_unanswered(&answer) {
        presence::check_silence().await;
    } else if !matches!(
        answer.status(),
        // Runique refuses these itself too, before the bot is asked.
        StatusCode::BAD_REQUEST | StatusCode::FORBIDDEN | StatusCode::PAYLOAD_TOO_LARGE
    ) {
        presence::heard();
    }
    answer
}

/// Whether `answer` is Runique's own, for a bot that can't be reached or takes too
/// long: it has no content, unlike the bot's.
fn is_unanswered(answer: &Response) -> bool {
    matches!(
        answer.status(),
        StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT
    ) && !answer.headers().contains_key(header::CONTENT_TYPE)
}

/// Hands the request over to the bot at another path, `target`, with its query.
pub async fn forward_to_bot_at(request: http::Request<Body>, target: &str) -> Response {
    match sent_to(request, target) {
        Ok(request) => forward_to_bot(request).await,
        Err(refusal) => refusal.into_response(),
    }
}

/// The same for a page a browser opens: without the bot, the answer has no content.
pub async fn forward_page_to_bot_at(request: http::Request<Body>, target: &str) -> Response {
    match sent_to(request, target) {
        Ok(request) => hand_over(request).await,
        Err(refusal) => refusal.into_response(),
    }
}

fn sent_to(
    mut request: http::Request<Body>,
    target: &str,
) -> Result<http::Request<Body>, StatusCode> {
    *request.uri_mut() = target.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(request)
}

/// The largest JSON read from the bot: a list of backups comes with their content.
const LARGEST_JSON: usize = 32 * 1024 * 1024;

/// Why the bot didn't answer: its status, 502 for an answer that can't be read,
/// and what it said of its refusal, if anything.
pub struct Refusal {
    pub status: StatusCode,
    /// What it names the refusal with.
    pub code: Option<String>,
    /// Its own words, in the language it chose.
    pub message: Option<String>,
    /// What the text of its `code` holds.
    pub params: Option<Value>,
}

impl Refusal {
    /// Whether the bot didn't answer at all.
    pub fn is_unanswered(&self) -> bool {
        self.code.as_deref() == Some(UNREACHABLE)
    }

    fn read(status: StatusCode, body: &Value) -> Self {
        let said = |name: &str| {
            body.get(name)
                .and_then(Value::as_str)
                .filter(|said| !said.trim().is_empty())
                .map(str::to_string)
        };
        Self {
            status,
            code: said("code"),
            message: said("error").or_else(|| said("message")),
            params: body.get("params").filter(|held| !held.is_null()).cloned(),
        }
    }
}

impl From<StatusCode> for Refusal {
    fn from(status: StatusCode) -> Self {
        Self::read(status, &Value::Null)
    }
}

/// What the bot answers at `path` for the visitor who sent `request`, whose
/// address and session it sees. The error is the status it refused with, 502
/// for an answer that can't be read.
pub async fn read_from_bot<T: DeserializeOwned>(
    request: &Parts,
    path: &str,
) -> Result<T, StatusCode> {
    read_from_bot_or_why(request, path)
        .await
        .map_err(|refusal| refusal.status)
}

/// The same, with what the bot said of its refusal for the pages that show it.
pub async fn read_from_bot_or_why<T: DeserializeOwned>(
    request: &Parts,
    path: &str,
) -> Result<T, Refusal> {
    let mut parts = request.clone();
    parts.method = http::Method::GET;
    // Read here, not by the browser: neither compressed nor "not modified".
    // What the visitor wrote stays here.
    for name in [
        header::ACCEPT_ENCODING,
        header::IF_NONE_MATCH,
        header::IF_MODIFIED_SINCE,
        header::CONTENT_LENGTH,
        header::CONTENT_TYPE,
        header::TRANSFER_ENCODING,
    ] {
        parts.headers.remove(name);
    }
    said_by_bot(forward_to_bot_at(http::Request::from_parts(parts, Body::empty()), path).await)
        .await
}

/// What the bot answers to `body`, sent to `path` for the visitor who sent
/// `request`: a page hands it what only the bot does. It must have come with the
/// header `X-CSRF-Token`, without which nothing written is forwarded.
pub async fn send_to_bot<B: Serialize + ?Sized>(
    request: &Parts,
    method: http::Method,
    path: &str,
    body: &B,
) -> Result<Value, Refusal> {
    let body = serde_json::to_vec(body).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut parts = request.clone();
    parts.method = method;
    parts.headers.remove(header::ACCEPT_ENCODING);
    parts.headers.remove(header::TRANSFER_ENCODING);
    parts.headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    parts
        .headers
        .insert(header::CONTENT_LENGTH, body.len().into());
    said_by_bot(forward_to_bot_at(http::Request::from_parts(parts, Body::from(body)), path).await)
        .await
}

async fn said_by_bot<T: DeserializeOwned>(answer: Response) -> Result<T, Refusal> {
    let status = answer.status();
    let body = to_bytes(answer.into_body(), LARGEST_JSON).await;
    if !status.is_success() {
        let said: Value = body
            .ok()
            .and_then(|body| serde_json::from_slice(&body).ok())
            .unwrap_or_default();
        return Err(Refusal::read(status, &said));
    }
    let body = body.map_err(|_| StatusCode::BAD_GATEWAY)?;
    Ok(serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_GATEWAY)?)
}
