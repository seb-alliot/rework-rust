//! Telling a browser that a page of another site may read an answer, for the
//! routes those pages call. The bot does it for every route (`cors.ts`); here
//! Runique's own layer only knows the dashboard and the origins the settings
//! name.
use reqwest::Url;
use runique::{
    axum::http::{HeaderMap, HeaderValue, header},
    prelude::*,
    translation::t,
};

use super::response::json_error;
use crate::settings::{SETTINGS, origin_of};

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
pub struct Caller(Option<HeaderValue>);

/// The page that calls, or the 403 for one that may not. The bot also lets
/// the white-label dashboards and the custom domains it knows in: this
/// server knows neither, and none of them calls the routes answered here.
pub fn caller(headers: &HeaderMap) -> std::result::Result<Caller, Response> {
    let Some(sent) = headers.get(header::ORIGIN) else {
        return Ok(Caller(None));
    };
    if sent.to_str().is_ok_and(is_allowed) {
        return Ok(Caller(Some(sent.clone())));
    }
    // Never the origin sent back, nor credentials: the list would protect nothing.
    let mut refusal = json_error(StatusCode::FORBIDDEN, &t("api.forbidden_origin"));
    vary_on_origin(&mut refusal);
    Err(refusal)
}

impl Caller {
    /// `response` with what lets the caller's page read it.
    pub fn may_read(self, mut response: Response) -> Response {
        let headers = response.headers_mut();
        match self.0 {
            Some(origin) => {
                headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
                headers.insert(
                    header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
                    HeaderValue::from_static("true"),
                );
            }
            // Without an origin, the dashboard's own, as the bot answers.
            None => {
                if let Ok(dashboard) = HeaderValue::from_str(&SETTINGS.dashboard_origin) {
                    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, dashboard);
                }
            }
        }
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

fn is_allowed(origin: &str) -> bool {
    let normalized = origin_of(origin);
    if normalized == SETTINGS.dashboard_origin
        || SETTINGS.extra_origins.contains(&normalized)
        || LOCAL_DASHBOARDS.contains(&normalized.as_str())
    {
        return true;
    }
    let Ok(origin) = Url::parse(origin) else {
        return false;
    };
    if !matches!(origin.scheme(), "http" | "https") {
        return false;
    }
    origin.host_str().is_some_and(|host| {
        matches!(host, "localhost" | "127.0.0.1")
            || host == KOTBO
            || host.ends_with(&format!(".{KOTBO}"))
    })
}
