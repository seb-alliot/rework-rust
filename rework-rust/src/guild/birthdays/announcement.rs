//! What an announcement says and how it looks, the real one and the one the dashboard
//! tries.
use runique::prelude::*;

use base_discord::{
    requests::messages::{Embed, Mentions, Message},
    server_content::server::{Member, Server},
};
use base_writing::sent_values::{cut_text, length};
use guild_core::placeholders;

/// Of an announcement without a color of its own, as the bot draws it.
const USUAL_COLOR: u32 = 0x5865f2;
/// The longest text Discord takes, alone then in a message made of containers.
pub const LONGEST_TEXT: usize = 2000;
const LONGEST_IN_CONTAINERS: usize = 4000;

/// The members as a sentence names them: `<@1>, <@2> et <@3>`.
pub fn mentions_of(user_ids: &[&str], lang: Lang) -> String {
    let named: Vec<String> = user_ids.iter().map(|id| format!("<@{id}>")).collect();
    let and = if lang == Lang::Fr { "et" } else { "and" };
    match named.as_slice() {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} {and} {second}"),
        [before @ .., last] => {
            // English keeps a comma before the last one.
            let comma = if lang == Lang::Fr { "" } else { "," };
            format!("{}{comma} {and} {last}", before.join(", "))
        }
    }
}

/// For a member alone: one of `templates` at random, else the usual text.
pub fn text_for_one(templates: &[&str], server: &Server, member: &Member, lang: Lang) -> String {
    match drawn(templates) {
        Some(template) => placeholders::filled(template, server, Some(member)),
        None => lang
            .get("bot.bday_announce_default")
            .replace("{user}", &format!("<@{}>", member.id())),
    }
}

/// For several members at once, whose `mentions` take the place of `{users}`.
pub fn text_for_several(
    template: Option<&str>,
    server: &Server,
    mentions: &str,
    lang: Lang,
) -> String {
    match template.filter(|template| !template.trim().is_empty()) {
        Some(template) => {
            placeholders::filled(&template.replace("{users}", mentions), server, None)
        }
        None => lang
            .get("bot.bday_announce_group")
            .replace("{users}", mentions),
    }
}

/// How an announcement looks, whatever it says.
pub struct Look<'a> {
    pub has_embed: bool,
    pub color: Option<&'a str>,
    pub image_url: Option<&'a str>,
}

impl Look<'_> {
    /// The messages that say `text`: one, unless Discord would refuse it for its length.
    /// The image closes the last one. Only `user_ids` are notified, and once.
    pub fn messages(&self, text: &str, mentions: &str, user_ids: &[&str]) -> Vec<Message> {
        let longest = match (self.has_embed, self.image_url) {
            (true, _) => LONGEST_IN_CONTAINERS.saturating_sub(length(mentions)),
            // Only the message that holds the image is made of containers.
            (false, Some(_)) if length(text.trim()) <= LONGEST_IN_CONTAINERS => {
                LONGEST_IN_CONTAINERS
            }
            (false, _) => LONGEST_TEXT,
        };
        let parts = in_parts(text, longest);
        let last = parts.len().saturating_sub(1);
        let mut unnamed: Vec<&str> = user_ids.to_vec();
        let mut messages = Vec::with_capacity(parts.len());
        for (at, part) in parts.into_iter().enumerate() {
            let (named, left): (Vec<&str>, Vec<&str>) = unnamed
                .into_iter()
                .partition(|id| self.has_embed || at == last || part.contains(&format!("<@{id}>")));
            unnamed = left;
            let image = self.image_url.filter(|_| at == last).map(str::to_string);
            let mut message = Message::default().notifying(Mentions::Only {
                users: named.into_iter().map(str::to_string).collect(),
                roles: Vec::new(),
            });
            if self.has_embed {
                // A name in an embed notifies nobody: it stays in the text of the message.
                message.content = (at == 0).then(|| mentions.to_string());
                message.embeds = vec![Embed {
                    description: Some(part.to_string()),
                    color: self.color.map_or(USUAL_COLOR, color_in),
                    image,
                    ..Embed::default()
                }];
            } else {
                message.content = Some(part.to_string());
                message.embeds.extend(image.map(|image| Embed {
                    color: USUAL_COLOR,
                    image: Some(image),
                    ..Embed::default()
                }));
            }
            messages.push(message);
        }
        messages
    }
}

/// `text` in parts of at most `longest`, cut between two words: a mention has no space.
pub fn in_parts(text: &str, longest: usize) -> Vec<&str> {
    let mut left = text.trim();
    let mut parts = Vec::new();
    while length(left) > longest {
        let fitting = cut_text(left, longest);
        let space = fitting.rfind(char::is_whitespace).filter(|at| *at > 0);
        let (part, after) = left.split_at(space.unwrap_or(fitting.len()));
        parts.push(part.trim_end());
        left = after.trim_start();
    }
    if !left.is_empty() {
        parts.push(left);
    }
    parts
}

/// `#RRGGBB` as Discord takes it.
fn color_in(written: &str) -> u32 {
    let digits = written.strip_prefix('#').unwrap_or(written);
    u32::from_str_radix(digits, 16).unwrap_or(USUAL_COLOR)
}

/// One of `texts` at random, the first one when the system can't draw.
fn drawn<'a>(texts: &[&'a str]) -> Option<&'a str> {
    let mut number = [0u8; 4];
    if getrandom::fill(&mut number).is_err() {
        return texts.first().copied();
    }
    let at = (u32::from_le_bytes(number) as usize).checked_rem(texts.len())?;
    texts.get(at).copied()
}
