//! Reading the transcripts written before they were data: whole pages of
//! HTML, read again as `parseTranscriptHtml` of the bot's
//! `transcriptService.ts` does. Such a page keeps neither identifiers nor
//! the attachments that aren't pictures.
use chrono::{NaiveDate, TimeDelta};
use runique::{
    prelude::{
        LazyLock, Regex,
        serde_json::{Map, Value, json},
    },
    regex::Captures,
};

use base::common::writing::format::iso_date;

/// A message as an old page shows it.
pub(crate) struct OldMessage {
    pub avatar_url: String,
    pub username: String,
    pub is_bot: bool,
    /// The date in ISO 8601; `None` when it can't be read.
    pub created_at: Option<String>,
    pub content: String,
    /// As Discord's API writes embeds.
    pub embeds: Vec<Value>,
    pub image_urls: Vec<String>,
}

macro_rules! patterns {
    ($($name:ident = $pattern:literal;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new($pattern).expect("the pattern of an old transcript is valid")
        });)*
    };
}

patterns! {
    AVATAR = r#"<img class="avatar" src="([^"]*?)""#;
    USERNAME = r#"<span class="username"[^>]*>([^<]*)</span>"#;
    TIMESTAMP = r#"<span class="timestamp">([^<]*)</span>"#;
    TEXT = r#"(?s)<div class="message-text">(.*?)</div>"#;
    PICTURE = r#"<img src="([^"]*?)" class="discord-img""#;
    USER_MENTION = r#"<span class="mention">(@[^<]*)</span>"#;
    CHANNEL_MENTION = r#"<span class="mention">(#[^<]*)</span>"#;
    INLINE_CODE = r#"<code class="inline-code">([^<]*)</code>"#;
    CODE_BLOCK = r"(?s)<pre><code[^>]*>(.*?)</code></pre>";
    STRONG = r"<strong>(.*?)</strong>";
    EMPHASIS = r"<em>(.*?)</em>";
    UNDERLINED = r"<u>(.*?)</u>";
    DELETED = r"<del>(.*?)</del>";
    LINK = r#"<a[^>]*href="([^"]*)"[^>]*>[^<]*</a>"#;
    EMOJI = r#"<img[^>]*class="discord-emoji"[^>]*alt="([^"]*)"[^>]*/?>"#;
    LINE_BREAK = r"<br\s*/?>";
    TAG = r"<[^>]+>";
    V2_TEXT = r#"(?s)<div class="v2-text">(.*?)</div>"#;
    V2_HEADING = r#"(?s)<span class="v2-heading v2-h([0-9])">(.*?)</span>"#;
    V2_SUBTEXT = r#"(?s)<span class="v2-subtext">(.*?)</span>"#;
    COLOR = r#"border-left-color:\s*([^"]+)"#;
    AUTHOR_ICON = r#"<img class="discord-embed-author-icon" src="([^"]*?)""#;
    AUTHOR_LINK = r#"<a class="discord-embed-author-link" href="([^"]*?)"[^>]*>([^<]*)</a>"#;
    AUTHOR_NAME = r#"(?s)<div class="discord-embed-author">.*?<span>([^<]*)</span>"#;
    TITLE_LINK = r#"<div class="discord-embed-title">\s*<a href="([^"]*?)"[^>]*>([^<]*)</a>"#;
    TITLE = r#"<div class="discord-embed-title">\s*([^<]+)"#;
    DESCRIPTION = r#"(?s)<div class="discord-embed-description">(.*?)</div>"#;
    FIELD = r#"(?s)<div class="discord-embed-field\s*(inline)?\s*">\s*<div class="discord-embed-field-name">([^<]*)</div>\s*<div class="discord-embed-field-value">(.*?)</div>"#;
    THUMBNAIL = r#"<img class="discord-embed-thumbnail" src="([^"]*?)""#;
    IMAGE = r#"<img class="discord-embed-image" src="([^"]*?)""#;
    FOOTER_TEXT = r#"(?s)<span class="discord-embed-footer-text">\s*(.*?)\s*</span>"#;
    FOOTER_ICON = r#"<img class="discord-embed-footer-icon" src="([^"]*?)""#;
    FOOTER_DATE = r"\s*•\s*.*$";
    OLD_DATE = r"(?i)^([0-9]{1,2})\s+([a-zéû]+)\.?\s+([0-9]{4})(?:,|\s+à)?\s+([0-9]{1,2}):([0-9]{2})$";
}

const MESSAGE_START: &str = r#"<div class="message-group">"#;
const EMBED_START: &str = r#"<div class="discord-embed""#;
const REACTIONS_START: &str = r#"<div class="reactions-list">"#;
const BOT_TAG: &str = r#"<span class="bot-tag">BOT</span>"#;
const FRENCH_MONTHS: [&str; 12] = [
    "janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc",
];

/// The group `at` of the first match of `pattern` in `text`.
fn first<'a>(pattern: &Regex, text: &'a str, at: usize) -> Option<&'a str> {
    Some(pattern.captures(text)?.get(at)?.as_str())
}

fn unescaped(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
}

/// The text of a piece of page, in Discord's Markdown.
fn without_tags(html: &str) -> String {
    let steps: [(&Regex, &str); 12] = [
        (&USER_MENTION, "${1}"),
        (&CHANNEL_MENTION, "${1}"),
        (&INLINE_CODE, "`${1}`"),
        (&CODE_BLOCK, "```\n${1}```"),
        (&STRONG, "**${1}**"),
        (&EMPHASIS, "*${1}*"),
        (&UNDERLINED, "__${1}__"),
        (&DELETED, "~~${1}~~"),
        (&LINK, "${1}"),
        (&EMOJI, "${1}"),
        (&LINE_BREAK, "\n"),
        (&TAG, ""),
    ];
    let mut text = html.to_string();
    for (pattern, written) in steps {
        text = pattern.replace_all(&text, written).into_owned();
    }
    text.trim().to_string()
}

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
fn embeds_in(block: &str) -> Vec<Value> {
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

/// The date of an old transcript, written by `Intl.DateTimeFormat('fr-FR')`
/// (« 16 juil. 2022, 09:14 » or « 16 juil. 2022 à 09:14 »). The bot ran in
/// UTC, so the time is read in UTC.
fn old_date(written: &str) -> Option<String> {
    let read = OLD_DATE.captures(written.trim())?;
    let month = read[2].to_lowercase();
    let month = FRENCH_MONTHS.iter().position(|known| *known == month)?;
    let number = |at: usize| read[at].parse::<i64>().ok();
    // A day or an hour beyond its month or its day runs into the next one.
    let first_day = NaiveDate::from_ymd_opt(
        i32::try_from(number(3)?).ok()?,
        u32::try_from(month).ok()? + 1,
        1,
    )?;
    let date = first_day.and_hms_opt(0, 0, 0)?
        + TimeDelta::days(number(1)? - 1)
        + TimeDelta::hours(number(4)?)
        + TimeDelta::minutes(number(5)?);
    Some(iso_date(&date))
}

/// The messages of an old page, in order.
pub(crate) fn messages_in(html: &str) -> Vec<OldMessage> {
    html.split(MESSAGE_START)
        .skip(1)
        .filter_map(|block| {
            let username = first(&USERNAME, block, 1)?;
            let written = first(&TIMESTAMP, block, 1);
            Some(OldMessage {
                avatar_url: first(&AVATAR, block, 1).unwrap_or_default().to_string(),
                username: unescaped(username),
                is_bot: block.contains(BOT_TAG),
                created_at: written.and_then(old_date),
                content: first(&TEXT, block, 1)
                    .map(|text| unescaped(&without_tags(text)))
                    .unwrap_or_default(),
                embeds: embeds_in(block),
                image_urls: PICTURE
                    .captures_iter(block)
                    .filter_map(|picture| Some(picture.get(1)?.as_str().to_string()))
                    .collect(),
            })
        })
        .collect()
}
