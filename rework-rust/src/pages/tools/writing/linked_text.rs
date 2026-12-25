//! What somebody wrote, its links to be opened, as `FeedbackContent.svelte`.
//! Shown by `components/data/linked_text.html`.
use runique::prelude::Serialize;

#[derive(Serialize)]
pub struct TextPart {
    text: String,
    is_link: bool,
}

/// `written`, cut around its `http://` and `https://` addresses.
pub fn cut_at_links(written: &str) -> Vec<TextPart> {
    let mut parts = Vec::new();
    let mut keep = |text: &str, is_link| {
        if !text.is_empty() {
            let text = text.to_string();
            parts.push(TextPart { text, is_link });
        }
    };
    let (mut rest, mut searched) = (written, 0);
    while let Some(found) = rest[searched..].find("http") {
        let start = searched + found;
        let Some(link) = link_at_start(&rest[start..]) else {
            searched = start + "http".len();
            continue;
        };
        keep(&rest[..start], false);
        keep(link, true);
        rest = &rest[start + link.len()..];
        searched = 0;
    }
    keep(rest, false);
    parts
}

/// The address `text` starts with, up to a space, a quote or an angle bracket.
fn link_at_start(text: &str) -> Option<&str> {
    let address = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))?;
    let ends = |sign: char| sign.is_whitespace() || matches!(sign, '<' | '>' | '"');
    let length = address.find(ends).unwrap_or(address.len());
    (length > 0).then(|| &text[..text.len() - address.len() + length])
}
