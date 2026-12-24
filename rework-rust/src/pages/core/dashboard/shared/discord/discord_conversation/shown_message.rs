//! A message as the page shows it.
use chrono::{Datelike, NaiveDate};
use chrono_tz::Tz;
use runique::{prelude::*, translation::current_lang};

use crate::dashboard::shared::{
    discord::{
        discord_conversation::{
            attachments::{Embed, Media, Reaction, ShownFile, Sticker},
            authors::ShownAuthor,
            components::Part,
        },
        discord_text::Piece,
    },
    writing::clock::{day_of_month, short_day},
};

/// A message as `discord_conversation` draws it.
#[derive(Serialize)]
pub struct ShownMessage {
    pub(super) id: String,
    /// `2026-12-21`, where the server is.
    pub(super) day: String,
    /// `21 décembre 2026`, above the first message of the day.
    pub(super) day_label: String,
    pub(super) is_new_day: bool,
    pub(super) author: ShownAuthor,
    pub(super) time: String,
    pub(super) iso: String,
    pub(super) is_edited: bool,
    pub(super) reply: Option<Reply>,
    pub(super) text: Vec<Piece>,
    /// The body of a message made of components (V2), in place of its text.
    pub(super) parts: Vec<Part>,
    pub(super) media: Vec<Media>,
    pub(super) files: Vec<ShownFile>,
    pub(super) stickers: Vec<Sticker>,
    pub(super) embeds: Vec<Embed>,
    /// The rows of buttons under a message.
    pub(super) rows: Vec<Part>,
    pub(super) reactions: Vec<Reaction>,
    /// What the search of the reader reads: its text, the titles and
    /// descriptions of its embeds.
    pub(super) searched: String,
}

#[derive(Serialize)]
pub(super) struct Reply {
    /// `message`, `command` or `gone`.
    pub(super) kind: &'static str,
    pub(super) author: Option<ShownAuthor>,
    pub(super) content: String,
    pub(super) command: String,
}

/// `21 déc. 2026, 18:30`, or `Dec 21, 2026, 6:30 PM`.
pub(super) fn moment(time: &DateTime<Tz>) -> String {
    let day = time.date_naive();
    if current_lang().code() == "fr" {
        format!(
            "{} {}, {}",
            short_day(day),
            day.year(),
            time.format("%H:%M")
        )
    } else {
        format!(
            "{}, {}, {}",
            short_day(day),
            day.year(),
            time.format("%-I:%M %p")
        )
    }
}

/// `21 décembre 2026`, or `December 21, 2026`.
pub(super) fn long_date(day: NaiveDate) -> String {
    if current_lang().code() == "fr" {
        format!("{} {}", day_of_month(day), day.year())
    } else {
        format!("{}, {}", day_of_month(day), day.year())
    }
}
