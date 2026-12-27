//! The public files of the dashboard (`apps/dashboard/public`), with the headers its
//! nginx gave them.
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
    tower_http::services::ServeDir,
};

use base_settings::{repository::root, text};

const ASSET_CACHE: &str = "public, max-age=31536000, immutable";
/// The service worker updates the others: always asked again.
const WORKER_CACHE: &str = "no-store, no-cache, must-revalidate, proxy-revalidate, max-age=0";
/// What the browser keeps a year, as the nginx of the dashboard did.
const LASTING: [&str; 10] = [
    "js", "css", "png", "jpg", "jpeg", "gif", "svg", "ico", "woff", "woff2",
];

/// The public files: `DASHBOARD_PUBLIC`, else `apps/dashboard/public`. The icons, the
/// images of the rank cards, the sounds, the manifest and the service worker.
static PUBLIC: LazyLock<PathBuf> = LazyLock::new(|| {
    text("DASHBOARD_PUBLIC").map_or_else(|| root().join("apps/dashboard/public"), PathBuf::from)
});

/// Whether `path` is that of a file rather than of a page: its last segment has an
/// extension.
pub fn is_file(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|name| name.contains('.'))
}

/// The file at the request's path; 404 when there is none.
pub async fn serve_file(request: Request) -> Response {
    let cache = cache_policy_of(request.uri().path());
    let answer = ServeDir::new(PUBLIC.as_path()).try_call(request).await;
    with_headers(answer.map(|response| response.map(Body::new)), cache)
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
    // A file missing today may be there tomorrow.
    let found = !response.status().is_client_error();
    let headers = response.headers_mut();
    add_security_headers(headers);
    // In development, a file changed must show at once.
    let cache = if is_dev() { Some("no-cache") } else { cache };
    if let Some(cache) = cache.filter(|_| found) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    }
    response
}

fn add_security_headers(headers: &mut HeaderMap) {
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
