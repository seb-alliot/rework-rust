//! Which hosts this server answers to, and what may be asked on a server's own domain:
//! its dashboard and its public pages. The rest (administration, the member's space,
//! the other servers) is closed there, as the bot closes it (`customDomainGate`).
use runique::{
    axum::{
        extract::Request,
        http::{Uri, header},
        middleware::Next,
    },
    prelude::*,
    translation::t,
    urlencoding,
};

use base_web::{
    custom_domain::{Domain, served_on, visiting},
    response::json_error,
};
use base_writing::format::is_discord_id;

/// The API of a dashboard: the bot's list, and the evidence it answers no more.
const API_PATHS: [&str; 6] = [
    "/api/branding",
    "/api/config",
    "/api/user/me",
    "/api/user/guilds",
    "/api/report-feedback",
    "/api/report-error",
];
const API_PREFIXES: [&str; 14] = [
    "/api/auth/",
    "/api/dashboard/",
    "/api/site-admin/",
    "/api/shop-admin/",
    "/api/site/collab/",
    "/api/feedback/",
    "/api/public/tickets/",
    "/api/public/appeal/",
    "/api/public/shop/",
    "/api/public/guilds/",
    // A form doesn't name its server: reading it checks that.
    "/api/public/forms/",
    "/api/public/custom-forms/",
    "/api/user/wrapped/guilds/",
    // Opened by who sees the sanctions of its server, or by its signature.
    "/api/public/sanction-evidence/",
];

/// What an identifier of a server follows in the API. Elsewhere, it is a member's, a
/// channel's or a role's.
const BEFORE_A_SERVER: [&str; 6] = [
    "guilds",
    "servers",
    "sources",
    "owned",
    "site-admin",
    "shop-admin",
];
const BEFORE_A_SERVER_IN_TWO: [(&str, &str); 4] = [
    ("site", "collab"),
    ("public", "tickets"),
    ("public", "appeal"),
    ("public", "shop"),
];

/// The first part of the pages about no server, or about several.
const CLOSED_PAGES: [&str; 11] = [
    ".well-known",
    "admin",
    "dev",
    "health",
    "me",
    "profile",
    "s",
    "t",
    "transcripts",
    "verify",
    "w",
];
/// The first part of the pages whose second one is a server.
const PAGES_OF_A_SERVER: [&str; 4] = ["dashboard", "appeal", "boutique", "support"];

/// Runique compares hosts with a list fixed when it starts, and a domain may be added
/// while it runs: this answers instead. Open in development, as Runique is.
pub async fn check_host(
    Extension(engine): Extension<AEngine>,
    request: Request,
    next: Next,
) -> Response {
    let Some(host) = host_of(&request) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if engine.security.hosts.is_host_allowed(host) {
        return next.run(request).await;
    }
    let Some(domain) = served_on(host) else {
        return if is_dev() {
            next.run(request).await
        } else {
            StatusCode::BAD_REQUEST.into_response()
        };
    };
    if let Some(refusal) = refusal(&domain, request.uri()) {
        return refusal;
    }
    visiting(domain, next.run(request)).await
}

/// HTTP/2 names the host in the address.
fn host_of(request: &Request) -> Option<&str> {
    let header = request.headers().get(header::HOST);
    header
        .and_then(|host| host.to_str().ok())
        .or_else(|| request.uri().authority().map(|host| host.as_str()))
}

/// `None` for what may be asked on `domain`.
fn refusal(domain: &Domain, uri: &Uri) -> Option<Response> {
    let is_api = uri.path().starts_with("/api/");
    let refused = |status: StatusCode, why: &str| {
        Some(if is_api {
            json_error(status, &t(why))
        } else {
            status.into_response()
        })
    };
    let invalid = || refused(StatusCode::BAD_REQUEST, "api.path_invalid");
    let Ok(path) = urlencoding::decode(uri.path()) else {
        return invalid();
    };
    // An ambiguous path is refused rather than corrected.
    if path.contains("..") || path.contains("//") || path.contains('\\') {
        return invalid();
    }
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    // Decoding may have shown an `/api/` the router doesn't see.
    if is_api != path.starts_with("/api/") {
        return invalid();
    }
    if is_api {
        let is_open = API_PATHS.contains(&&*path)
            || API_PREFIXES.iter().any(|prefix| path.starts_with(prefix));
        if !is_open {
            return refused(StatusCode::NOT_FOUND, "api.closed_on_domain");
        }
        if servers_in_api(&parts).any(|id| !domain.opens(id)) {
            return refused(StatusCode::FORBIDDEN, "api.server_out_of_domain");
        }
        return None;
    }
    let first = parts.first().copied().unwrap_or_default();
    let is_open =
        !CLOSED_PAGES.contains(&first) && server_of_page(&parts).is_none_or(|id| domain.opens(id));
    if is_open {
        return None;
    }
    refused(StatusCode::NOT_FOUND, "api.closed_on_domain")
}

fn servers_in_api<'a>(parts: &'a [&'a str]) -> impl Iterator<Item = &'a str> {
    let at = |place: Option<usize>| place.and_then(|place| parts.get(place)).copied();
    parts.iter().enumerate().filter_map(move |(place, id)| {
        let before = at(place.checked_sub(1))?;
        let names_a_server = BEFORE_A_SERVER.contains(&before)
            || at(place.checked_sub(2))
                .is_some_and(|earlier| BEFORE_A_SERVER_IN_TWO.contains(&(earlier, before)));
        (names_a_server && is_discord_id(id)).then_some(*id)
    })
}

/// `/{guild_id}/…`, or `/dashboard/{guild_id}/…` and its like.
fn server_of_page<'a>(parts: &[&'a str]) -> Option<&'a str> {
    let first = parts.first().copied()?;
    let id = if PAGES_OF_A_SERVER.contains(&first) {
        parts.get(1).copied()?
    } else {
        first
    };
    is_discord_id(id).then_some(id)
}
