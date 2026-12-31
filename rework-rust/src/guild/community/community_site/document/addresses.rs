//! The addresses a page may hold: of a link, of an image, of a video.
use reqwest::Url;
use runique::prelude::serde_json::Value;

use super::sent::{LONGEST, text};
use base_writing::format::is_row_id;

const LONGEST_ANCHOR: usize = 120;
const IMAGES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "avif"];
/// Where the images sent to a site are served, whatever its name.
const SENT_IMAGES: &str = "/s/_/a/";

/// `http`, `https` or `mailto`, a path of the site, or an anchor of the page.
pub(super) fn link(sent: &Value) -> Option<String> {
    let sent = text(sent, LONGEST).trim();
    if let Some(anchor) = sent.strip_prefix('#') {
        let is_anchor = (1..=LONGEST_ANCHOR).contains(&anchor.len())
            && anchor
                .bytes()
                .all(|letter| is_word(letter) || letter == b'-');
        return is_anchor.then(|| sent.to_string());
    }
    if sent.starts_with('/') {
        // `//host` would be another site.
        let is_path = !sent.starts_with("//")
            && sent
                .bytes()
                .all(|letter| is_word(letter) || b"-./~%?=&#+:@".contains(&letter));
        return is_path.then(|| sent.to_string());
    }
    let address = Url::parse(sent).ok()?;
    matches!(address.scheme(), "http" | "https" | "mailto").then(|| address.to_string())
}

/// `https`, or an image sent to a site.
pub(crate) fn image(sent: &Value) -> Option<String> {
    let sent = text(sent, LONGEST).trim();
    if sent.starts_with('/') {
        return is_sent_image(sent).then(|| sent.to_string());
    }
    let address = Url::parse(sent).ok()?;
    (address.scheme() == "https").then(|| address.to_string())
}

fn is_sent_image(path: &str) -> bool {
    let file = path.strip_prefix(SENT_IMAGES);
    file.and_then(|file| file.split_once('.'))
        .is_some_and(|(id, kind)| is_row_id(id) && IMAGES.contains(&kind))
}

/// Whether `id` names a video, or a channel, of `provider`.
pub(super) fn is_video(provider: &str, id: &str) -> bool {
    let digits = |id: &str, count: std::ops::RangeInclusive<usize>| {
        count.contains(&id.len()) && id.bytes().all(|letter| letter.is_ascii_digit())
    };
    match provider {
        "youtube" => id.len() == 11 && id.bytes().all(|letter| is_word(letter) || letter == b'-'),
        "twitch" => {
            let is_channel = |letter: u8| {
                letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'_'
            };
            id.strip_prefix('v').is_some_and(|id| digits(id, 5..=15))
                || (3..=25).contains(&id.len()) && id.bytes().all(is_channel)
        }
        _ => digits(id, 5..=12),
    }
}

fn is_word(letter: u8) -> bool {
    letter.is_ascii_alphanumeric() || letter == b'_'
}
