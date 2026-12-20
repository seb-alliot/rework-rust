//! The pages the TypeScript bot writes, under the dashboard's paths: the
//! servers' websites, the shared recaps and the previews
//! of links. They keep the headers the bot gives them.
use runique::axum::{
    extract::Request,
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::Response,
};

use super::files;
use crate::{bot::relay::forward_to_bot_at, settings::SETTINGS};

/// The host the website is served under: the bot only serves those of a
/// dashboard it knows.
const SITE_HOST: &str = "x-kotbo-site-host";
/// Proves the host was set here (`SITE_PROXY_SECRET`).
const SITE_SECRET: &str = "x-kotbo-site-proxy-secret";

/// Those who come for a link's preview: they get one, the others the
/// dashboard. Search engines read the real page.
const CRAWLERS: [&str; 24] = [
    "discordbot",
    "twitterbot",
    "facebookexternalhit",
    "facebookcatalog",
    "slackbot",
    "slack-imgproxy",
    "telegrambot",
    "whatsapp",
    "linkedinbot",
    "embedly",
    "redditbot",
    "mastodon",
    "pleroma",
    "misskey",
    "iframely",
    "skypeuripreview",
    "vkshare",
    "flipboard",
    "bitlybot",
    "nuzzel",
    "snapchat",
    "bluesky",
    "opengraph",
    "applebot-preview",
];

/// Where the bot answers `uri`, if it is one of its pages.
pub fn bot_path_of(uri: &Uri) -> Option<String> {
    let path = uri.path();
    let asked = uri.path_and_query().map_or(path, |asked| asked.as_str());
    if path == "/s" || path.starts_with("/s/") {
        Some(format!("/api/site/render{asked}"))
    } else if path.starts_with("/w/") {
        Some(asked.to_owned())
    } else {
        None
    }
}

/// The bot's page at `target`, under this host.
pub async fn serve_bot_page(mut request: Request, target: &str) -> Response {
    mark_as_website_request(request.headers_mut());
    forward_to_bot_at(request, target).await
}

pub fn is_preview_crawler(headers: &HeaderMap) -> bool {
    headers
        .get(header::USER_AGENT)
        .and_then(|agent| agent.to_str().ok())
        .is_some_and(|agent| {
            CRAWLERS
                .iter()
                .any(|crawler| contains_ignoring_case(agent, crawler))
        })
}

/// The preview of the page, with its title and image. Without one, the
/// crawler gets the dashboard: a missing preview never breaks a link.
pub async fn serve_link_preview(request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let asked = parts
        .uri
        .path_and_query()
        .map_or("/", |asked| asked.as_str());
    let target = format!("/api/og/preview?path={}", urlencoding::encode(asked));
    let answer = forward_to_bot_at(Request::from_parts(parts.clone(), body), &target).await;
    let status = answer.status();
    if status == StatusCode::NOT_FOUND || status.is_server_error() {
        return files::serve_dashboard_page(Request::from_parts(parts, Default::default())).await;
    }
    answer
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

/// Whether `text` holds `word`, written in lower case, whatever the case.
fn contains_ignoring_case(text: &str, word: &str) -> bool {
    text.as_bytes()
        .windows(word.len())
        .any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}
