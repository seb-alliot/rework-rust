//! The emoji picker of a form: every Unicode emoji, and those of the server,
//! which the browser asks the bot for when it opens.
use runique::prelude::Serialize;

use crate::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept,
        translated_texts::{Texts, text_with, texts},
    },
};

/// The bot's own limit for a new emoji, in KiB.
const HEAVIEST: usize = 256;

/// `{name}`, `{term}`, `{used}` and `{total}` are filled in the browser.
static TEXTS: &[&str] = &[
    "common_back",
    "d1_emoji_catalog_failed",
    "d1_emoji_catalog_loading",
    "d1_emoji_categories",
    "d1_emoji_hover_hint",
    "d1_emoji_no_match",
    "d1_emoji_open_picker",
    "d1_emoji_recent",
    "d1_emoji_remove",
    "d1_emoji_search",
    "d1_emoji_selected",
    "d1_emoji_server_empty",
    "d1_emoji_server_loading",
    "d1_emoji_server_slots",
    "d1_emoji_server_unavailable",
    "d1_emoji_this_server",
    "d1_emoji_upload_bad_format",
    "d1_emoji_upload_drop",
    "d1_emoji_upload_failed",
    "d1_emoji_upload_name",
    "d1_emoji_upload_submit",
    "d1_emoji_upload_title",
    "studio_open_from_picker",
];

/// As `components/forms/emojis.html` takes it.
#[derive(Serialize)]
pub struct Emojis {
    /// Where the server's emojis are read, and a new one sent.
    server_emojis: String,
    /// In bytes.
    heaviest: usize,
    hint: String,
    /// Where an emoji is made, offered to who may add one.
    studio: String,
    text: &'static Texts,
}

impl Emojis {
    pub fn of(guild_id: &str) -> Self {
        let max = HEAVIEST.to_string();
        let text = kept((TEXTS.as_ptr().addr(), TEXTS.len()), || {
            let mut text = texts(TEXTS);
            text.insert(
                "too_heavy",
                text_with("d1_emoji_upload_too_big", &[("max", &max)]),
            );
            text
        });
        Self {
            server_emojis: format!("/api/dashboard/guilds/{guild_id}/emojis"),
            heaviest: HEAVIEST * 1024,
            hint: text_with("d1_emoji_upload_hint", &[("max", &max)]),
            studio: link_to(guild_id, "/studio"),
            text,
        }
    }
}
