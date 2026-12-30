//! The embeds of a message, made containers as the bot does (`patchV2.ts`).
use runique::prelude::serde_json::{self, Map, Value};

use super::{
    components::{Accessory, Component, Text},
    embed::Embed,
    linked_titles::{emoji_for, link, starts_with_emoji},
    unwritable,
};
use crate::{DiscordError, server_content::emojis::Emojis};
use base_writing::sent_values::{cut_text, length};

/// The flag of a message made of components alone.
pub(in crate::requests) const IS_CONTAINERS: u64 = 1 << 15;

const USUAL_COLOR: u32 = 0x5865f2;

/// The text Discord takes in a message made of components, where embeds hold 6000.
const LONGEST_TEXT: usize = 4000;

/// The room left for the texts of a message, which its embeds share.
struct Room(usize);

impl Room {
    /// `text`, cut to what still fits; `None` once there is nothing left to show.
    fn take(&mut self, text: String) -> Option<String> {
        let asked = length(&text);
        if asked <= self.0 {
            self.0 -= asked;
            return Some(text).filter(|text| !text.is_empty());
        }
        let longest = self.0.checked_sub(1).filter(|longest| *longest > 0)?;
        let cut = format!("{}…", cut_text(&text, longest));
        self.0 -= length(&cut);
        Some(cut)
    }
}

/// `message` with its embeds made containers. It notifies nobody unless it says
/// so.
pub(in crate::requests) fn converted(
    message: Value,
    emojis: &Emojis,
) -> Result<Value, DiscordError> {
    let Value::Object(mut message) = message else {
        return Err(DiscordError::Refused(400));
    };
    message.entry("allowed_mentions").or_insert_with(nobody);

    let embeds: Vec<Value> = match message.get_mut("embeds") {
        Some(Value::Array(embeds)) => embeds.drain(..).filter(Value::is_object).collect(),
        _ => Vec::new(),
    };
    if embeds.is_empty() {
        return Ok(Value::Object(message));
    }
    message.remove("embeds");
    let said = message.get("content").and_then(Value::as_str);
    let mut room = Room(LONGEST_TEXT.saturating_sub(said.map_or(0, length)));
    let mut parts = Vec::with_capacity(embeds.len() + 1);
    parts.extend(text_of(&mut message));
    parts.extend(embeds.iter().map(|embed| {
        let (color, parts) = color_and_parts(embed, emojis, &mut room);
        Component::container(Some(color), parts)
    }));
    put_first(&mut message, &parts)?;
    Ok(Value::Object(message))
}

/// `message` for one already made of components, which takes no plain text.
pub(super) fn text_over_containers(message: Value) -> Result<Value, DiscordError> {
    let Value::Object(mut message) = message else {
        return Err(DiscordError::Refused(400));
    };
    let text = text_of(&mut message);
    // Without a text, the components it already has stay.
    if text.is_some() {
        put_first(&mut message, &Vec::from_iter(text))?;
    }
    Ok(Value::Object(message))
}

fn nobody() -> Value {
    let parse = ("parse".to_owned(), Value::Array(Vec::new()));
    Value::Object(Map::from_iter([parse]))
}

/// The plain text, taken out of the message.
fn text_of(message: &mut Map<String, Value>) -> Option<Component> {
    let content = message.remove("content")?;
    let content = content.as_str().filter(|content| !content.is_empty())?;
    Some(Component::text(content))
}

/// Writes `parts` before the message's own components.
fn put_first(message: &mut Map<String, Value>, parts: &[Component]) -> Result<(), DiscordError> {
    let parts = parts.iter().map(serde_json::to_value);
    let mut components: Vec<Value> = parts.collect::<Result<_, _>>().map_err(unwritable)?;
    if let Some(Value::Array(own)) = message.remove("components") {
        components.extend(own);
    }
    let flags = message.get("flags").and_then(Value::as_u64).unwrap_or(0);
    message.insert("components".to_owned(), Value::Array(components));
    message.insert("flags".to_owned(), Value::from(flags | IS_CONTAINERS));
    Ok(())
}

/// The text at `path` in the embed, `None` when it is empty.
fn text_at<'a>(embed: &'a Value, path: &[&str]) -> Option<&'a str> {
    let found = path.iter().try_fold(embed, |value, name| value.get(name))?;
    found.as_str().filter(|text| !text.is_empty())
}

/// `embed` as a container which holds `rows` too, as a panel shows its buttons: under
/// an embed posted as it is, they stay outside.
pub async fn container_with(embed: &Embed, rows: Vec<Component>) -> Component {
    let emojis = Emojis::of_discord().await;
    let (color, mut parts) = color_and_parts(&embed.written(), &emojis, &mut Room(LONGEST_TEXT));
    parts.extend(rows);
    Component::container(Some(color), parts)
}

fn color_and_parts(embed: &Value, emojis: &Emojis, room: &mut Room) -> (u32, Vec<Component>) {
    let color = embed
        .get("color")
        .and_then(Value::as_u64)
        .and_then(|color| u32::try_from(color).ok())
        .unwrap_or(USUAL_COLOR);

    // The title and the footer take their place first: the description, then the fields,
    // are what is cut.
    let title = title(embed, emojis).and_then(|title| room.take(title));
    let footer = text_at(embed, &["footer", "text"]);
    let footer = footer.and_then(|footer| room.take(format!("-# {footer}")));
    let description = text_at(embed, &["description"]);
    let description = description.and_then(|text| room.take(text.to_owned()));

    let mut parts = head(embed, title, description);
    if let Some(fields) = embed.get("fields").and_then(Value::as_array)
        && !fields.is_empty()
    {
        parts.push(Component::separator(true));
        parts.extend(fields.iter().filter_map(|field| {
            let (name, value) = (text_at(field, &["name"])?, text_at(field, &["value"])?);
            let text = room.take(format!("**{name}**\n{value}"))?;
            Some(Component::text(text))
        }));
    }
    if let Some(url) = text_at(embed, &["image", "url"]) {
        parts.push(Component::gallery([url.to_owned()]));
    }
    if let Some(footer) = footer {
        parts.push(Component::separator(false));
        parts.push(Component::text(footer));
    }
    (color, parts)
}

/// The title and the description, with the small picture beside the first.
fn head(embed: &Value, title: Option<String>, description: Option<String>) -> Vec<Component> {
    let mut texts = title.into_iter().chain(description);
    let mut parts = Vec::new();
    if let Some(url) = text_at(embed, &["thumbnail", "url"]) {
        // Discord takes no picture beside nothing: the bot fails on an embed
        // without a title there, here the picture goes beside what comes next.
        parts.push(match texts.next() {
            Some(text) => Component::section(vec![Text::new(text)], Accessory::thumbnail(url)),
            None => Component::gallery([url.to_owned()]),
        });
    }
    parts.extend(texts.map(Component::text));
    parts
}

/// The author, then the title: a heading, unless it leads somewhere, since
/// Discord draws no link in a heading.
fn title(embed: &Value, emojis: &Emojis) -> Option<String> {
    let author = text_at(embed, &["author", "name"]).map(|name| {
        let name = name.trim();
        let url = text_at(embed, &["author", "url"]);
        let linked = url.and_then(|url| link(name, url));
        format!("**{}**\n", linked.as_deref().unwrap_or(name))
    });
    let title = text_at(embed, &["title"])
        .map(str::trim)
        .filter(|title| !title.is_empty());
    if author.is_none() && title.is_none() {
        return None;
    }
    let author = author.unwrap_or_default();
    let Some(title) = title else {
        return Some(format!("{author}### Info"));
    };

    // The link covers the title alone: the emoji stays out of it.
    let emoji = Some(title)
        .filter(|title| !starts_with_emoji(title))
        .and_then(emoji_for)
        .map(|emoji| format!("{} ", emojis.draw(emoji)))
        .unwrap_or_default();
    let linked = text_at(embed, &["url"]).and_then(|url| link(title, url));
    Some(match linked {
        Some(linked) => format!("{author}{emoji}**{linked}**"),
        None => format!("{author}### {emoji}{title}"),
    })
}
