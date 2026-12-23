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

/// Hands the request over to the TypeScript bot.
pub async fn forward_to_bot(request: http::Request<Body>) -> Response {
    BOT.forward(request).await
}

/// Hands the request over to the bot at another path, `target`, with its query.
pub async fn forward_to_bot_at(mut request: http::Request<Body>, target: &str) -> Response {
    match target.parse() {
        Ok(uri) => *request.uri_mut() = uri,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    }
    forward_to_bot(request).await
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
    for name in [
        header::ACCEPT_ENCODING,
        header::IF_NONE_MATCH,
        header::IF_MODIFIED_SINCE,
    ] {
        parts.headers.remove(name);
    }
    let answer = forward_to_bot_at(http::Request::from_parts(parts, Body::empty()), path).await;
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
