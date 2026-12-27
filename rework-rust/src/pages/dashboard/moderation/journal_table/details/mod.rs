//! The details of a journal entry: a line of text the bot writes as
//! `Name (<@id>) | Salon: <#id> | Raison: …`, cut in pieces to show.
//!
//! Members write part of it. Nothing here is HTML: the template escapes it all.
mod bare_ids;
mod pieces;

use runique::prelude::*;

pub use bare_ids::ids_in;
use pieces::{Mention, Piece, hidden_id, id_within, is_id, is_link, mention, plain};
pub use pieces::{channel_in, channel_of_field, leading_member};
use tools::writing::translated_texts::{text, text_with};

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

/// The keys whose value is what a member wrote: a proof, shown as it is.
const VERBATIM_KEYS: [&str; 5] = [
    "contenu",
    "contenu d'origine",
    "nouveau contenu",
    "avant",
    "après",
];

/// The keys whose value is a file sent with a message; the next ones are alone.
const FILE_KEYS: [&str; 3] = ["pièces jointes", "pièce jointe", "attachments"];

/// The names Discord's identifiers stand for.
#[derive(Default)]
pub struct Names {
    pub guild_id: String,
    pub channels: HashMap<String, String>,
    pub roles: HashMap<String, String>,
    /// Those the page knows; the others are left unnamed.
    pub members: HashMap<String, String>,
}

#[derive(Serialize, Default)]
pub struct Details {
    pub short: Vec<Field>,
    pub long: Vec<Field>,
    /// The files sent with the message, then the message in Discord.
    links: Vec<Link>,
    #[serde(skip)]
    channel_id: Option<String>,
}

#[derive(Serialize)]
struct Link {
    label: String,
    href: String,
    icon: &'static str,
}

#[derive(Serialize)]
pub struct Field {
    key: Option<String>,
    value: Vec<Piece>,
}

/// Who an entry is about: their name, and their identifier when it is known.
pub struct Author {
    pub name: String,
    pub id: Option<String>,
}

impl Details {
    /// `channel_id`: where the entry comes from, when its text doesn't say.
    pub fn of(details: &str, channel_id: Option<&str>, names: &Names) -> Self {
        let mut read = Self::default();
        let body = match leading_member(details) {
            Some((_, _, rest)) => rest,
            None => details,
        };
        let fields: Vec<(Option<&str>, &str)> = body
            .split('|')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| match part.split_once(':') {
                // A link has a `:` of its own.
                Some((key, value)) if !is_link(part) => (Some(key.trim()), value.trim()),
                _ => (None, part),
            })
            .collect();
        let is_key =
            |key: Option<&str>, name: &str| key.is_some_and(|key| key.to_lowercase() == name);
        let is_message = fields.iter().any(|(key, _)| is_key(*key, "contenu"));
        let mut message_id = None;
        for (key, value) in fields {
            if is_key(key, "salon")
                && let Some((Mention::Channel(id), _)) = mention(value)
            {
                read.channel_id.get_or_insert_with(|| id.to_string());
                continue;
            }
            let is_file = key.is_none() || FILE_KEYS.iter().any(|name| is_key(key, name));
            if is_file && is_link(value) {
                let place = (read.links.len() + 1).to_string();
                read.links.push(Link {
                    label: text_with("lg_attachment_n", &[("n", &place)]),
                    href: value.to_string(),
                    icon: "file",
                });
                continue;
            }
            if is_message && is_key(key, "id") && is_id(value) {
                message_id = Some(value);
                continue;
            }
            let is_noise = is_key(key, "contenu") && value == EMPTY_MESSAGE;
            let is_verbatim = VERBATIM_KEYS.iter().any(|name| is_key(key, name));
            let value = names.read(value, is_verbatim);
            let length: usize = value.iter().map(|piece| piece.text.chars().count()).sum();
            if is_noise || (key.is_none() && length == 0) {
                continue;
            }
            let is_long = length > LONG || TEXT_KEYS.iter().any(|name| is_key(key, name));
            let field = Field {
                key: key.map(|key| names.text(key)),
                value,
            };
            if is_long {
                read.long.push(field);
            } else {
                read.short.push(field);
            }
        }
        if read.channel_id.is_none() {
            read.channel_id = channel_id.filter(|id| !id.is_empty()).map(str::to_string);
        }
        if let Some((message_id, channel_id)) = message_id.zip(read.channel_id.as_deref()) {
            read.links.push(Link {
                label: text("lg_open_message"),
                href: format!(
                    "https://discord.com/channels/{}/{channel_id}/{message_id}",
                    names.guild_id
                ),
                icon: "external-link",
            });
        }
        read
    }

    pub fn channel_id(&self) -> Option<&str> {
        self.channel_id.as_deref()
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
        let name = plain(&Names::default().read(user, true)).trim().to_string();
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
    /// `written` on one line, without links.
    pub fn text(&self, written: &str) -> String {
        plain(&self.read(written, false))
    }

    /// What `id` is called, with the sign of what it is.
    fn name_of(&self, id: &str) -> Option<String> {
        let channel = self.channels.get(id).map(|name| format!("#{name}"));
        channel.or_else(|| {
            let name = self.roles.get(id).or_else(|| self.members.get(id))?;
            Some(format!("@{name}"))
        })
    }

    /// `written` with its mentions named; the members' identifiers are left out.
    /// `is_verbatim`: nothing else of it is changed.
    fn read(&self, written: &str, is_verbatim: bool) -> Vec<Piece> {
        let readable = |text: String| {
            if is_verbatim {
                text
            } else {
                bare_ids::named(&text, self)
            }
        };
        let mut pieces = Vec::new();
        let mut plain = String::new();
        let mut rest = written;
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
                Mention::Member(id) => {
                    plain.push('@');
                    let name = self.members.get(id).cloned();
                    plain.push_str(&name.unwrap_or_else(|| text("act_unknown_member_name")));
                }
                Mention::Role(id) => {
                    plain.push('@');
                    let name = self.roles.get(id).cloned();
                    plain.push_str(&name.unwrap_or_else(|| text("act_unknown_role_name")));
                }
                Mention::Channel(id) => {
                    if !plain.is_empty() {
                        pieces.push(Piece::text(readable(std::mem::take(&mut plain))));
                    }
                    let name = self
                        .channels
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| text("lg_unknown_channel_name"));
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
        let mut plain = readable(plain);
        if !is_verbatim {
            bare_ids::without_last_colon(&mut plain);
        }
        if !plain.trim().is_empty() {
            pieces.push(Piece::text(plain));
        }
        pieces
    }
}
