//! The preview of a link to one of our pages, with its title and its image, for the network
//! that comes for it: `guild_public_pages::link_previews` writes it.
use runique::{
    axum::{
        body::Body,
        extract::Request,
        http::{HeaderMap, StatusCode, header},
        response::{IntoResponse, Response},
    },
    prelude::{AEngine, ClientIp},
};

use super::from_bot::asked_by;
use base_web::request::VisitorIp;
use guild_public_pages::link_previews::preview;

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

/// The preview of the page asked for, with its title and its image, for who comes for it.
/// The request is given back for the others, and when there is no preview: they get the
/// page, a missing preview never breaks a link.
pub async fn link_preview(request: Request) -> Result<Response, Box<Request>> {
    if !is_preview_crawler(request.headers()) {
        return Err(Box::new(request));
    }
    let Some(engine) = request.extensions().get::<AEngine>().cloned() else {
        return Err(Box::new(request));
    };
    let (parts, body) = request.into_parts();
    let ip = parts.extensions.get::<ClientIp>();
    let visitor = VisitorIp(ip.map(|ClientIp(ip)| *ip));
    let asked = asked_by(&parts.uri);
    let sent = Request::from_parts(parts.clone(), body);
    // On the heap: the pages that ask for it hold this future whole.
    let written = Box::pin(preview(&engine, &visitor, asked, sent)).await;
    let answer = written.unwrap_or_else(IntoResponse::into_response);
    let status = answer.status();
    if status == StatusCode::NOT_FOUND || status.is_server_error() {
        return Err(Box::new(Request::from_parts(parts, Body::empty())));
    }
    Ok(answer)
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

/// Whether `text` holds `word`, written in lower case, whatever the case.
fn contains_ignoring_case(text: &str, word: &str) -> bool {
    text.as_bytes()
        .windows(word.len())
        .any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}
