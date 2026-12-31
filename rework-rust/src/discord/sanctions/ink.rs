//! What the panels of the module are written with: the texts in the language of the server
//! and the emojis of the bot.
use runique::{chrono::NaiveDateTime, translation::Lang};

use base_discord::server_content::emojis::Emojis;

pub struct Ink {
    pub lang: Lang,
    emojis: Emojis,
}

impl Ink {
    pub async fn of(lang: Lang) -> Self {
        Self {
            lang,
            emojis: Emojis::of_discord().await,
        }
    }

    /// The text `key` of the bot, each `{name}` of `values` replaced.
    pub fn say(&self, key: &str, values: &[(&str, &str)]) -> String {
        guild_moderation::bot_texts::said(self.lang, key, values)
    }

    /// The emoji the bot knows under `name`. Drawn alone: what the members wrote is left as
    /// it is.
    pub fn icon(&self, name: &str) -> String {
        self.emojis.draw(&format!(":{name}:"))
    }
}

/// How long ago, or in how long.
pub fn relative(date: NaiveDateTime) -> String {
    format!("<t:{}:R>", date.and_utc().timestamp())
}

/// The day, then how long ago.
pub fn day(date: NaiveDateTime) -> String {
    format!("<t:{}:d> ({})", date.and_utc().timestamp(), relative(date))
}
