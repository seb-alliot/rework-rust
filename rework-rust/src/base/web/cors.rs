//! Telling a browser that a page of another site may read an answer, for the
//! routes those pages call. The bot does it for every route (`cors.ts`).
//!
//! Runique's own layer (`with_cors` in `main.rs`) answers the preflights and
//! the origins it lists, the dashboard's and those of `CORS_ALLOWED_ORIGINS`:
//! nothing is written by hand for them. What is here is what that layer has
//! no way to say: an origin known by its shape (`*.kotbo.fr`, a local port),
//! the 403 for an origin that may not call, and `*` on some paths only.
use reqwest::Url;
use runique::{
    axum::http::{HeaderMap, HeaderValue, header},
    prelude::*,
    translation::t,
};

use super::{custom_domain::visited, response::json_error};
use base_settings::{SETTINGS, origin_of};

const METHODS: &str = "GET, POST, PUT, PATCH, DELETE, OPTIONS";
const HEADERS: &str = "Content-Type, Authorization, Accept, Origin, X-Requested-With, Cache-Control, Pragma, If-None-Match, X-Kotbo-API-Key, X-API-Key";
const EXPOSED: &str = "ETag, X-Rank-Card-Preview";
const KEPT_SECONDS: &str = "86400";
const EVERYONE: &str = "*";
/// Kotbo's own website and its other sites.
const KOTBO: &str = "kotbo.fr";
/// Where the dashboard runs while it is being written.
const LOCAL_DASHBOARDS: [&str; 2] = ["http://localhost:5173", "http://localhost:3000"];

/// The page a request comes from, once it is known to be allowed.
pub enum Caller {
    /// No other site, or one Runique's layer lists: it writes the headers.
    KnownToRunique,
    /// A site allowed by its shape, which that layer can't list.
    Elsewhere(HeaderValue),
}

/// The page that calls, or the 403 for one that may not. The bot also lets
/// the white-label dashboards in: this server doesn't know them, and none of
/// them calls the routes answered here.
pub fn caller(headers: &HeaderMap) -> std::result::Result<Caller, Response> {
    let Some(sent) = headers.get(header::ORIGIN) else {
        return Ok(Caller::KnownToRunique);
    };
    match sent.to_str().ok().and_then(allowed) {
        Some(Allowed::ByRunique) => return Ok(Caller::KnownToRunique),
        Some(Allowed::ByShape) => return Ok(Caller::Elsewhere(sent.clone())),
        None => {}
    }
    // Never the origin sent back, nor credentials: the list would protect nothing.
    let mut refusal = json_error(StatusCode::FORBIDDEN, &t("api.forbidden_origin"));
    vary_on_origin(&mut refusal);
    Err(refusal)
}

impl Caller {
    /// `response` with what lets the caller's page read it.
    pub fn may_read(self, mut response: Response) -> Response {
        let Self::Elsewhere(origin) = self else {
            return response;
        };
        let headers = response.headers_mut();
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
            HeaderValue::from_static("true"),
        );
        vary_on_origin(&mut response);
        shared(&mut response);
        response
    }
}

/// `response` readable from any page: what is public by nature, such as the
/// discovery of an MCP server.
pub fn open_to_all(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static(EVERYONE),
    );
    shared(&mut response);
    response
}

fn vary_on_origin(response: &mut Response) {
    response
        .headers_mut()
        .append(header::VARY, HeaderValue::from_static("Origin"));
}

/// What the bot says on every answer, whoever calls.
fn shared(response: &mut Response) {
    let headers = response.headers_mut();
    for (name, value) in [
        (header::ACCESS_CONTROL_ALLOW_METHODS, METHODS),
        (header::ACCESS_CONTROL_ALLOW_HEADERS, HEADERS),
        (header::ACCESS_CONTROL_EXPOSE_HEADERS, EXPOSED),
        (header::ACCESS_CONTROL_MAX_AGE, KEPT_SECONDS),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
}

/// Who lets an origin in.
enum Allowed {
    ByRunique,
    ByShape,
}

fn allowed(origin: &str) -> Option<Allowed> {
    let normalized = origin_of(origin);
    // A server's own domain calls itself: there is no other site to let in.
    if visited().is_some_and(|domain| normalized == domain.address())
        || normalized == SETTINGS.dashboard_origin
        || SETTINGS.extra_origins.contains(&normalized)
    {
        return Some(Allowed::ByRunique);
    }
    if LOCAL_DASHBOARDS.contains(&normalized.as_str()) {
        return Some(Allowed::ByShape);
    }
    let origin = Url::parse(origin).ok()?;
    if !matches!(origin.scheme(), "http" | "https") {
        return None;
    }
    let host = origin.host_str()?;
    let has_the_shape = matches!(host, "localhost" | "127.0.0.1")
        || host
            .strip_suffix(KOTBO)
            .is_some_and(|under| under.is_empty() || under.ends_with('.'));
    has_the_shape.then_some(Allowed::ByShape)
}
