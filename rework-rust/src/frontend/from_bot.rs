//! The pages the TypeScript bot writes, under the dashboard's paths: the
//! servers' websites and the previews of links, those of the shared recaps
//! (`/w/`) included. They keep the headers the bot gives them.
use runique::axum::{
    body::Body,
    extract::Request,
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    response::Response,
};

use base_bot::relay::{forward_page_to_bot_at, forward_to_bot_at};
use base_settings::SETTINGS;

/// The host the website is served under: the bot only serves those of a
/// dashboard it knows.
const SITE_HOST: &str = "x-kotbo-site-host";
/// Proves the host was set here (`SITE_PROXY_SECRET`).
const SITE_SECRET: &str = "x-kotbo-site-proxy-secret";

/// Those who come for a link's preview: they get one, the others the
/// page. Search engines read the real page.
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

/// `/s/…`: the page of a website, under this host.
pub async fn serve_website(mut request: Request) -> Response {
    let target = format!("/api/site/render{}", asked_by(request.uri()));
    mark_as_website_request(request.headers_mut());
    forward_page_to_bot_at(request, &target).await
}

/// The preview of the page asked for, with its title and its image, for who comes for it.
/// The request is given back for the others, and when there is no preview: they get the
/// page, a missing preview never breaks a link.
pub async fn link_preview(request: Request) -> Result<Response, Request> {
    if !is_preview_crawler(request.headers()) {
        return Err(request);
    }
    let (parts, body) = request.into_parts();
    let asked = asked_by(&parts.uri);
    let target = format!("/api/og/preview?path={}", urlencoding::encode(asked));
    let answer = forward_to_bot_at(Request::from_parts(parts.clone(), body), &target).await;
    let status = answer.status();
    if status == StatusCode::NOT_FOUND || status.is_server_error() {
        return Err(Request::from_parts(parts, Body::empty()));
    }
    Ok(answer)
}

fn asked_by(uri: &Uri) -> &str {
    uri.path_and_query().map_or("/", |asked| asked.as_str())
}

fn is_preview_crawler(headers: &HeaderMap) -> bool {
    headers
        .get(header::USER_AGENT)
        .and_then(|agent| agent.to_str().ok())
        .is_some_and(|agent| {
            CRAWLERS
                .iter()
                .any(|crawler| contains_ignoring_case(agent, crawler))
        })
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
