//! The details of a journal entry: a line of text the bot writes as
//! `Name (<@id>) | Salon: <#id> | Raison: …`, cut in pieces to show.
//!
//! Members write part of it. Nothing here is HTML: the template escapes it all.
use runique::prelude::*;

/// Above it, a value takes a line of its own.
const LONG: usize = 50;
/// What the bot writes for a message without text.
const EMPTY_MESSAGE: &str = "_vide_";
/// The keys whose value always takes a line of its own.
const TEXT_KEYS: [&str; 9] = [
    "contenu",
    "raison",
    "description",
    "reason",
    "contenu d'origine",
    "nouveau contenu",
    "arguments",
    "avant",
    "après",
];

/// The names Discord's identifiers stand for.
#[derive(Default)]
pub struct Names {
    pub guild_id: String,
    pub channels: HashMap<String, String>,
    pub roles: HashMap<String, String>,
}

#[derive(Serialize, Default)]
pub struct Details {
    pub short: Vec<Field>,
    pub long: Vec<Field>,
}

#[derive(Serialize)]
pub struct Field {
    key: Option<String>,
    value: Vec<Piece>,
}

/// Some text, or a channel to open in Discord.
#[derive(Serialize, Debug, PartialEq)]
pub struct Piece {
    text: String,
    href: Option<String>,
}

/// Who an entry is about: their name, and their identifier when it is known.
pub struct Author {
    pub name: String,
    pub id: Option<String>,
}

enum Mention<'a> {
    Member(&'a str),
    Role(&'a str),
    Channel(&'a str),
}

impl Details {
    pub fn of(details: &str, names: &Names) -> Self {
        let mut read = Self::default();
        let body = match leading_member(details) {
            Some((_, _, rest)) => rest,
            None => details,
        };
        let fields: Vec<(Option<&str>, &str)> = body
            .split('|')
            .map(str::trim)
            .filter(|part| !part.is_empty() && !is_link(part))
            .map(|part| match part.split_once(':') {
                Some((key, value)) => (Some(key.trim()), value.trim()),
                None => (None, part),
            })
            // The attachments are Discord's links, dead after a day.
            .filter(|(key, value)| {
                let is_channel = key.is_some_and(|key| key.eq_ignore_ascii_case("salon"));
                !is_link(value) && !(is_channel && value.starts_with("<#"))
            })
            .collect();
        let is_key =
            |key: Option<&str>, name: &str| key.is_some_and(|key| key.to_lowercase() == name);
        let is_message = fields.iter().any(|(key, _)| is_key(*key, "contenu"));
        for (key, value) in fields {
            let is_noise = (is_message && is_key(key, "id") && is_id(value))
                || (is_key(key, "contenu") && value == EMPTY_MESSAGE);
            let value = names.read(value);
            let length: usize = value.iter().map(|piece| piece.text.chars().count()).sum();
            if is_noise || (key.is_none() && length == 0) {
                continue;
            }
            let is_long = length > LONG || TEXT_KEYS.iter().any(|name| is_key(key, name));
            let field = Field {
                key: key.map(|key| plain(&names.read(key))),
                value,
            };
            if is_long {
                read.long.push(field);
            } else {
                read.short.push(field);
            }
        }
        read
    }
}

impl Author {
    /// Both come from the same place: the details often name someone else, the
    /// target of a command.
    pub fn of(user: &str, details: &str) -> Self {
        if let Some((name, id, _)) = leading_member(details) {
            return Self {
                name: name.to_string(),
                id: Some(id.to_string()),
            };
        }
        let name = plain(&Names::default().read(user)).trim().to_string();
        let id = id_within(user).or_else(|| {
            // `… name (<@id>)`, further in the details.
            let start = details.find(&format!("{name} (<@"))?;
            id_within(&details[start..])
        });
        Self {
            id: id.map(str::to_string),
            name: if name.is_empty() {
                user.to_string()
            } else {
                name
            },
        }
    }
}

impl Names {
    /// `text` with its mentions named; the members' identifiers are left out.
    fn read(&self, text: &str) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut plain = String::new();
        let mut rest = text;
        while let Some(start) = rest.find(['<', '(']) {
            let (before, found) = rest.split_at(start);
            plain.push_str(before);
            if let Some(after) = hidden_id(found) {
                rest = after;
                continue;
            }
            let Some((mention, after)) = mention(found) else {
                // Neither a mention nor an identifier: the sign is text.
                plain.push_str(&found[..1]);
                rest = &found[1..];
                continue;
            };
            rest = after;
            match mention {
                Mention::Member(_) => plain.push_str("@utilisateur"),
                Mention::Role(id) => {
                    plain.push('@');
                    plain.push_str(self.roles.get(id).map_or("role-inconnu", String::as_str));
                }
                Mention::Channel(id) => {
                    if !plain.is_empty() {
                        pieces.push(Piece::text(std::mem::take(&mut plain)));
                    }
                    let name = self
                        .channels
                        .get(id)
                        .map_or("salon-inconnu", String::as_str);
                    pieces.push(Piece {
                        text: format!("#{name}"),
                        href: Some(format!(
                            "https://discord.com/channels/{}/{id}",
                            self.guild_id
                        )),
                    });
                }
            }
        }
        plain.push_str(rest);
        if !plain.trim().is_empty() {
            pieces.push(Piece::text(plain));
        }
        pieces
    }
}

impl Piece {
    fn text(text: String) -> Self {
        Self { text, href: None }
    }
}

fn plain(pieces: &[Piece]) -> String {
    pieces.iter().map(|piece| piece.text.as_str()).collect()
}

/// `Name (<@id>)` at the start of `details`: the name, the identifier, and what
/// comes after.
fn leading_member(details: &str) -> Option<(&str, &str, &str)> {
    let first = details.split('|').next()?;
    let open = first.find("(<@")?;
    let name = first[..open].trim();
    let (Mention::Member(id), after) = mention(&details[open + 1..])? else {
        return None;
    };
    (!name.is_empty()).then_some(())?;
    Some((name, id, after.strip_prefix(')')?))
}

/// What follows `(<@id>)` or `(id)`, when `text` starts with one.
fn hidden_id(text: &str) -> Option<&str> {
    let inside = text.strip_prefix('(')?;
    if let Some((Mention::Member(_), after)) = mention(inside) {
        return after.strip_prefix(')');
    }
    let (id, after) = inside.split_once(')')?;
    is_id(id).then_some(after)
}

/// The mention `text` starts with, and what comes after.
fn mention(text: &str) -> Option<(Mention<'_>, &str)> {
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
fn id_within(text: &str) -> Option<&str> {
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

fn is_id(text: &str) -> bool {
    (15..=25).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_link(text: &str) -> bool {
    let is_web = text.starts_with("https://") || text.starts_with("http://");
    is_web && !text.contains(char::is_whitespace)
}
