//! What Discord draws in a text for a page to show it: the emojis of a server,
//! the mentions.
use runique::prelude::*;

use base_writing::format::is_discord_id;

/// As `components/data/emoji_text.html` takes it.
#[derive(Serialize)]
pub struct Piece {
    #[serde(rename = "type")]
    kind: &'static str,
    value: String,
    url: String,
    name: String,
}

/// `text` cut around the emojis of a server (`<:name:id>`), shown as images.
pub fn pieces(text: &str) -> Vec<Piece> {
    pieces_named(text, &|_| None)
}

/// The same with its mentions (`<@id>`, `<@&id>`, `<#id>`): `names` holds what
/// to write, by id.
pub fn pieces_naming(text: &str, names: &HashMap<String, String>) -> Vec<Piece> {
    pieces_named(text, &|id| names.get(id).cloned())
}

/// The same with what to write asked of `name_of`, by id.
pub fn pieces_named(text: &str, name_of: &impl Fn(&str) -> Option<String>) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let (before, tag) = rest.split_at(start);
        plain.push_str(before);
        let drawn = tag.find('>').and_then(|end| {
            let inside = &tag[1..end];
            Some((
                end,
                custom_emoji(inside).or_else(|| mention(inside, name_of))?,
            ))
        });
        rest = match drawn {
            Some((end, drawn)) => {
                if !plain.is_empty() {
                    pieces.push(Piece::plain(std::mem::take(&mut plain)));
                }
                pieces.push(drawn);
                &tag[end + 1..]
            }
            None => {
                plain.push('<');
                &tag[1..]
            }
        };
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        pieces.push(Piece::plain(plain));
    }
    pieces
}

/// The emoji of `:name:id`, or `a:name:id` for an animated one.
fn custom_emoji(tag: &str) -> Option<Piece> {
    let mut parts = tag.split(':');
    let extension = match parts.next()? {
        "" => "webp",
        "a" => "gif",
        _ => return None,
    };
    let (name, id) = (parts.next()?, parts.next()?);
    let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    (is_id && parts.next().is_none()).then(|| Piece {
        kind: "emoji",
        value: String::new(),
        url: format!("https://cdn.discordapp.com/emojis/{id}.{extension}?size=48"),
        name: name.to_owned(),
    })
}

/// The id of a mention without its `<` and `>`: `@id`, `@!id`, `@&id` or `#id`.
pub fn mentioned_id(tag: &str) -> Option<&str> {
    let id = ["@!", "@&", "@", "#"]
        .iter()
        .find_map(|mark| tag.strip_prefix(mark))?;
    is_discord_id(id).then_some(id)
}

/// The ids of the members a text mentions.
pub fn mentioned_members(text: &str) -> impl Iterator<Item = &str> {
    text.split('<').skip(1).filter_map(|rest| {
        let tag = rest.split_once('>')?.0;
        mentioned_id(tag).filter(|_| tag.starts_with('@') && !tag.starts_with("@&"))
    })
}

fn mention(tag: &str, name_of: &impl Fn(&str) -> Option<String>) -> Option<Piece> {
    Some(Piece {
        kind: "mention",
        value: name_of(mentioned_id(tag)?)?,
        url: String::new(),
        name: String::new(),
    })
}

impl Piece {
    fn plain(value: String) -> Self {
        Self {
            kind: "text",
            value,
            url: String::new(),
            name: String::new(),
        }
    }
}
