//! Reading the transcripts written before they were data: whole pages of
//! HTML, read again as `parseTranscriptHtml` of the bot's
//! `transcriptService.ts` does. Such a page keeps neither identifiers nor
//! the attachments that aren't pictures.
mod embeds;
mod page_text;
mod patterns;

use runique::{
    chrono::{NaiveDate, TimeDelta},
    prelude::serde_json::Value,
};

use base_writing::format::iso_date;
use embeds::embeds_in;
use page_text::{first, unescaped, without_tags};
use patterns::{AVATAR, OLD_DATE, PICTURE, TEXT, TIMESTAMP, USERNAME};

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

const MESSAGE_START: &str = r#"<div class="message-group">"#;
const EMBED_START: &str = r#"<div class="discord-embed""#;
const REACTIONS_START: &str = r#"<div class="reactions-list">"#;
const BOT_TAG: &str = r#"<span class="bot-tag">BOT</span>"#;
const FRENCH_MONTHS: [&str; 12] = [
    "janv", "févr", "mars", "avr", "mai", "juin", "juil", "août", "sept", "oct", "nov", "déc",
];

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
