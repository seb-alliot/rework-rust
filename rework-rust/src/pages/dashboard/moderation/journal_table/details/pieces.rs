//! The mentions, the links and the identifiers of a line.
use runique::prelude::*;

/// Some text, or a channel to open in Discord.
#[derive(Serialize, Debug, PartialEq)]
pub struct Piece {
    pub(super) text: String,
    pub(super) href: Option<String>,
}

pub(super) enum Mention<'a> {
    Member(&'a str),
    Role(&'a str),
    Channel(&'a str),
}

impl Piece {
    pub(super) fn text(text: String) -> Self {
        Self { text, href: None }
    }
}

pub(super) fn plain(pieces: &[Piece]) -> String {
    pieces.iter().map(|piece| piece.text.as_str()).collect()
}

/// What follows `(<@id>)` or `(id)`, when `text` starts with one.
pub(super) fn hidden_id(text: &str) -> Option<&str> {
    let inside = text.strip_prefix('(')?;
    if let Some((Mention::Member(_), after)) = mention(inside) {
        return after.strip_prefix(')');
    }
    let (id, after) = inside.split_once(')')?;
    is_id(id).then_some(after)
}

/// The mention `text` starts with, and what comes after.
pub(super) fn mention(text: &str) -> Option<(Mention<'_>, &str)> {
    let (inside, after) = text.strip_prefix('<')?.split_once('>')?;
    let known = |id: &'_ str| is_id(id);
    let mention = if let Some(id) = inside.strip_prefix('#') {
        known(id).then_some(Mention::Channel(id))
    } else if let Some(id) = inside.strip_prefix("@&") {
        known(id).then_some(Mention::Role(id))
    } else {
        let id = inside.strip_prefix('@')?;
        let id = id.strip_prefix('!').unwrap_or(id);
        known(id).then_some(Mention::Member(id))
    }?;
    Some((mention, after))
}

/// The first identifier in `text`: `<@id>`, else `(id)`.
pub(super) fn id_within(text: &str) -> Option<&str> {
    let mentioned = text
        .match_indices("<@")
        .find_map(|(at, _)| match mention(&text[at..]) {
            Some((Mention::Member(id), _)) => Some(id),
            _ => None,
        });
    mentioned.or_else(|| {
        text.match_indices('(').find_map(|(at, _)| {
            let (id, _) = text[at + 1..].split_once(')')?;
            is_id(id).then_some(id)
        })
    })
}

pub(super) fn is_id(text: &str) -> bool {
    (15..=25).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) fn is_link(text: &str) -> bool {
    let is_web = text.starts_with("https://") || text.starts_with("http://");
    is_web && !text.contains(char::is_whitespace)
}

/// `Name (<@id>)` at the start of `details`: the name, the identifier, and what
/// comes after.
pub fn leading_member(details: &str) -> Option<(&str, &str, &str)> {
    let first = details.split('|').next()?;
    let open = first.find("(<@")?;
    let name = first[..open].trim();
    let (Mention::Member(id), after) = mention(&details[open + 1..])? else {
        return None;
    };
    (!name.is_empty()).then_some(())?;
    Some((name, id, after.strip_prefix(')')?))
}

/// The channel `details` name as where it happened: `Salon: <#id>`.
pub fn channel_in(details: &str) -> Option<&str> {
    details.split('|').find_map(channel_of_field)
}

/// The same for one of the fields of `details`.
pub fn channel_of_field(field: &str) -> Option<&str> {
    let (key, value) = field.split_once(':')?;
    match mention(value.trim())? {
        (Mention::Channel(id), _) if key.trim().to_lowercase() == "salon" => Some(id),
        _ => None,
    }
}
