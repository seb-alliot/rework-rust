//! The embeds of an old page, written as Discord's API writes them.
use runique::{
    prelude::serde_json::{Map, Value, json},
    regex::Captures,
};

use super::{
    EMBED_START, MESSAGE_START, REACTIONS_START,
    page_text::{first, unescaped, without_tags},
    patterns::{
        AUTHOR_ICON, AUTHOR_LINK, AUTHOR_NAME, COLOR, DESCRIPTION, FIELD, FOOTER_DATE, FOOTER_ICON,
        FOOTER_TEXT, IMAGE, THUMBNAIL, TITLE, TITLE_LINK, V2_HEADING, V2_SUBTEXT, V2_TEXT,
    },
};

/// The text of a Components V2 container as the old writer drew it: `v2-text`
/// blocks in the embed, without a description.
fn v2_text(embed: &str) -> Option<String> {
    let blocks: Vec<String> = V2_TEXT
        .captures_iter(embed)
        .filter_map(|block| {
            let block = block.get(1)?.as_str();
            let headed = V2_HEADING.replace_all(block, |heading: &Captures| {
                let level = heading[1].parse().unwrap_or(0);
                format!("{} {}", "#".repeat(level), &heading[2])
            });
            let noted = V2_SUBTEXT.replace_all(&headed, "-# ${1}");
            Some(unescaped(&without_tags(&noted))).filter(|text| !text.is_empty())
        })
        .collect();
    (!blocks.is_empty()).then(|| blocks.join("\n\n"))
}

/// The number a colour written in hexadecimal is, as `parseInt(…, 16)`
/// reads it: its first hexadecimal digits.
fn color_number(written: &str) -> Option<u32> {
    let written = written.replacen('#', "", 1);
    let digits: String = written
        .trim_start()
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .take(8)
        .collect();
    u32::from_str_radix(&digits, 16).ok()
}

/// A text that isn't empty, under `name`.
fn put_text(embed: &mut Map<String, Value>, name: &str, text: Option<String>) {
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        embed.insert(name.to_string(), Value::String(text));
    }
}

/// `{ url }` when there is an address.
fn picture(address: Option<&str>) -> Option<Value> {
    address
        .filter(|address| !address.is_empty())
        .map(|address| json!({ "url": address }))
}

/// An embed of an old page, as Discord's API writes one.
fn embed_in(html: &str) -> Value {
    let author_link = AUTHOR_LINK.captures(html);
    let author_name = match &author_link {
        Some(link) => Some(unescaped(&link[2])),
        None => first(&AUTHOR_NAME, html, 1).map(unescaped),
    };
    let title_link = TITLE_LINK.captures(html);
    let title = match &title_link {
        Some(link) => Some(unescaped(&link[2])),
        None => first(&TITLE, html, 1).map(|title| unescaped(title.trim())),
    };
    let description = match first(&DESCRIPTION, html, 1) {
        Some(description) => Some(unescaped(&without_tags(description))),
        None => v2_text(html),
    };
    let fields: Vec<_> = FIELD
        .captures_iter(html)
        .map(|field| {
            json!({
                "name": unescaped(&field[2]),
                "value": unescaped(&without_tags(&field[3])),
                "inline": field.get(1).is_some(),
            })
        })
        .collect();
    let footer = first(&FOOTER_TEXT, html, 1)
        .map(|footer| unescaped(FOOTER_DATE.replace(footer, "").trim()))
        .filter(|footer| !footer.is_empty());

    let mut embed = Map::new();
    put_text(&mut embed, "title", title);
    put_text(
        &mut embed,
        "url",
        title_link.as_ref().map(|link| link[1].to_string()),
    );
    put_text(&mut embed, "description", description);
    if let Some(color) = first(&COLOR, html, 1).and_then(|color| color_number(color.trim())) {
        embed.insert("color".to_string(), json!(color));
    }
    if let Some(name) = author_name.filter(|name| !name.is_empty()) {
        let mut author = Map::new();
        author.insert("name".to_string(), Value::String(name));
        put_text(
            &mut author,
            "url",
            author_link.as_ref().map(|link| link[1].to_string()),
        );
        put_text(
            &mut author,
            "icon_url",
            first(&AUTHOR_ICON, html, 1).map(str::to_string),
        );
        embed.insert("author".to_string(), Value::Object(author));
    }
    if !fields.is_empty() {
        embed.insert("fields".to_string(), Value::Array(fields));
    }
    if let Some(thumbnail) = picture(first(&THUMBNAIL, html, 1)) {
        embed.insert("thumbnail".to_string(), thumbnail);
    }
    if let Some(image) = picture(first(&IMAGE, html, 1)) {
        embed.insert("image".to_string(), image);
    }
    if let Some(text) = footer {
        let mut footer = Map::new();
        footer.insert("text".to_string(), Value::String(text));
        put_text(
            &mut footer,
            "icon_url",
            first(&FOOTER_ICON, html, 1).map(str::to_string),
        );
        embed.insert("footer".to_string(), Value::Object(footer));
    }
    Value::Object(embed)
}

/// The embeds of a message: each runs to the next one, to the reactions or to
/// the end of the message.
pub(super) fn embeds_in(block: &str) -> Vec<Value> {
    let mut embeds = Vec::new();
    let mut rest = block;
    while let Some(start) = rest.find(EMBED_START) {
        let after = &rest[start + EMBED_START.len()..];
        let length = [EMBED_START, MESSAGE_START, REACTIONS_START]
            .into_iter()
            .filter_map(|mark| after.find(mark))
            .min()
            .unwrap_or(after.len());
        let end = start + EMBED_START.len() + length;
        embeds.push(embed_in(&rest[start..end]));
        rest = &rest[end..];
    }
    embeds
}
