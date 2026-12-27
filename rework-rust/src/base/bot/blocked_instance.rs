//! An instance Kotbo's administration hasn't allowed is closed: the bot refuses its
//! whole API but a few routes (`apps/bot/src/services/system/instanceBlock.ts`), and so
//! do the routes rewritten here. The pages still open, under a banner that says why.
use std::borrow::Cow;

use runique::{
    axum::{extract::Request, middleware::Next},
    prelude::*,
    translation::t,
};

use super::presence::{self, BLOCKED};

/// Signing in, what other services ask, and what the dashboard needs to open.
const OPEN: [&str; 3] = ["/api/auth/", "/api/internal/", "/api/public/stats/"];
const OPEN_PAGES_OF_API: [&str; 3] = ["/api/user/me", "/api/user/guilds", "/api/user/servers"];

#[derive(Serialize)]
struct WhyClosed<'a> {
    error: Cow<'a, str>,
    code: &'static str,
    reason: Option<String>,
}

/// Refuses what reads the API or writes anything while the instance is blocked.
pub async fn refuse_while_blocked(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let is_read = matches!(request.method().as_str(), "GET" | "HEAD" | "OPTIONS");
    let is_closed = (path.starts_with("/api/") || !is_read) && !is_open(path);
    if !is_closed {
        return next.run(request).await;
    }
    // Aside: no request waits for the bot because of this.
    if presence::is_uncertain() {
        tokio::spawn(presence::refresh());
    }
    let Some(block) = presence::block() else {
        return next.run(request).await;
    };
    let why = WhyClosed {
        error: t("api.instance_blocked"),
        code: BLOCKED,
        reason: block.reason,
    };
    (StatusCode::FORBIDDEN, Json(why)).into_response()
}

fn is_open(path: &str) -> bool {
    OPEN.iter().any(|open| path.starts_with(open)) || OPEN_PAGES_OF_API.contains(&path)
}
