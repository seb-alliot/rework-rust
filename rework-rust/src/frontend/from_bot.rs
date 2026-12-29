//! The pages the TypeScript bot writes, under the dashboard's paths: the
//! servers' websites. They keep the headers the bot gives them.
use runique::axum::{
    extract::Request,
    http::{HeaderMap, HeaderValue, Uri, header},
    response::Response,
};

use base_bot::relay::forward_page_to_bot_at;
use base_settings::SETTINGS;

/// The host the website is served under: the bot only serves those of a
/// dashboard it knows.
const SITE_HOST: &str = "x-kotbo-site-host";
/// Proves the host was set here (`SITE_PROXY_SECRET`).
const SITE_SECRET: &str = "x-kotbo-site-proxy-secret";

/// `/s/…`: the page of a website, under this host.
pub async fn serve_website(mut request: Request) -> Response {
    let target = format!("/api/site/render{}", asked_by(request.uri()));
    mark_as_website_request(request.headers_mut());
    forward_page_to_bot_at(request, &target).await
}

pub(super) fn asked_by(uri: &Uri) -> &str {
    uri.path_and_query().map_or("/", |asked| asked.as_str())
}

/// Says which host the website is served under, as the dashboard's nginx did.
fn mark_as_website_request(headers: &mut HeaderMap) {
    headers.remove(SITE_SECRET);
    match headers.get(header::HOST).cloned() {
        Some(host) => headers.insert(SITE_HOST, host),
        None => headers.remove(SITE_HOST),
    };
    if let Some(secret) = SETTINGS
        .site_proxy_secret
        .as_deref()
        .and_then(|secret| HeaderValue::from_str(secret).ok())
    {
        headers.insert(SITE_SECRET, secret);
    }
}
