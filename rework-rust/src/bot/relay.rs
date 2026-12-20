//! Handing requests over to the TypeScript bot.
use runique::{
    axum::{body::Body, http},
    prelude::*,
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
