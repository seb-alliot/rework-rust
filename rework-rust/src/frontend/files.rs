//! The built dashboard (`bun run build` in `apps/dashboard`), with the headers
//! its nginx gave it.
use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use runique::{
    axum::{
        body::Body,
        extract::Request,
        http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
        response::{IntoResponse, Response},
    },
    prelude::is_dev,
    tower_http::services::{ServeDir, ServeFile},
};

use crate::{
    settings::{SETTINGS, text},
    startup::root,
};

/// Built with each deployment: never kept.
const PAGE_CACHE: &str = "no-cache, must-revalidate";
/// Its name changes with its content: kept a year.
const ASSET_CACHE: &str = "public, max-age=31536000, immutable";
/// The service worker updates the others: always asked again.
const WORKER_CACHE: &str = "no-store, no-cache, must-revalidate, proxy-revalidate, max-age=0";
/// What the browser keeps a year, as the nginx of the dashboard did.
const LASTING: [&str; 10] = [
    "js", "css", "png", "jpg", "jpeg", "gif", "svg", "ico", "woff", "woff2",
];

/// The built dashboard: `DASHBOARD_DIST`, else `apps/dashboard/dist`. `None`
/// when it isn't built.
static DIST: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    let dist =
        text("DASHBOARD_DIST").map_or_else(|| root().join("apps/dashboard/dist"), PathBuf::from);
    dist.join("index.html").is_file().then_some(dist)
});

/// The dashboard's own policy: its page has inline scripts and styles. The
/// API is on the same origin, its WebSockets with it.
static POLICY: LazyLock<HeaderValue> = LazyLock::new(|| {
    let sockets = SETTINGS.dashboard_origin.replacen("http", "ws", 1);
    let policy = format!(
        "default-src 'self'; \
         script-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net; \
         style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; \
         style-src-elem 'self' 'unsafe-inline' https://fonts.googleapis.com; \
         img-src 'self' data: https:; \
         media-src 'self' https:; \
         connect-src 'self' {sockets} https://cdn.jsdelivr.net; \
         font-src 'self' data: https://fonts.gstatic.com; \
         frame-src 'self'; \
         frame-ancestors 'none';"
    );
    HeaderValue::from_str(&policy)
        .unwrap_or_else(|_| HeaderValue::from_static("default-src 'self'"))
});

/// Said once at start-up: in production, the dashboard comes from here.
pub fn warn_if_not_built() {
    if DIST.is_none() && !is_dev() {
        eprintln!("Dashboard non compilé : `bun run build` dans apps/dashboard");
    }
}

/// A path the dashboard's router answers rather than a file: its last segment
/// has no extension.
pub fn is_client_route(path: &str) -> bool {
    !path
        .rsplit('/')
        .next()
        .is_some_and(|name| name.contains('.'))
}

/// The file at the request's path; 404 when there is none.
pub async fn serve_file(request: Request) -> Response {
    let Some(dist) = DIST.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cache = cache_policy_of(request.uri().path());
    let answer = ServeDir::new(dist)
        .precompressed_gzip()
        .try_call(request)
        .await;
    with_headers(answer.map(|response| response.map(Body::new)), cache)
}

/// The dashboard's page, which opens the page asked for.
pub async fn serve_dashboard_page(request: Request) -> Response {
    let Some(dist) = DIST.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let answer = ServeFile::new(dist.join("index.html"))
        .precompressed_gzip()
        .try_call(request)
        .await;
    with_headers(
        answer.map(|response| response.map(Body::new)),
        Some(PAGE_CACHE),
    )
}

fn cache_policy_of(path: &str) -> Option<&'static str> {
    if path == "/sw.js" {
        return Some(WORKER_CACHE);
    }
    let extension = Path::new(path).extension()?.to_str()?;
    LASTING
        .iter()
        .any(|lasting| lasting.eq_ignore_ascii_case(extension))
        .then_some(ASSET_CACHE)
}

fn with_headers(answer: std::io::Result<Response>, cache: Option<&'static str>) -> Response {
    let Ok(mut response) = answer else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let headers = response.headers_mut();
    add_security_headers(headers);
    // In development, a new build must show at once.
    let cache = if is_dev() { Some("no-cache") } else { cache };
    if let Some(cache) = cache {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    }
    // The same path may come compressed or not.
    headers.insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    response
}

fn add_security_headers(headers: &mut HeaderMap) {
    headers.insert(header::CONTENT_SECURITY_POLICY, POLICY.clone());
    if !is_dev() {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    for (name, value) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFERRER_POLICY, "strict-origin-when-cross-origin"),
        (
            HeaderName::from_static("permissions-policy"),
            "geolocation=(), camera=(), microphone=()",
        ),
        (
            HeaderName::from_static("cross-origin-resource-policy"),
            "same-site",
        ),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
}
