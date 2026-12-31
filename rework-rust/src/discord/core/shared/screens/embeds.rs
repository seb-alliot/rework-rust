//! The embeds of the bot, by what they say (`apps/bot/src/utils/embeds.ts`).
use runique::translation::Lang;

use crate::language::said;
use base_discord::{requests::messages::Embed, server_content::emojis::Emojis};

const SUCCESS: u32 = 0x57f287;
const DANGER: u32 = 0xed4245;
const INFO: u32 = 0x5865f2;

/// What was asked is done.
pub async fn success(lang: Lang, title: &str, description: String) -> Embed {
    said_by(lang, ":success:", SUCCESS, title, description).await
}

/// What was asked couldn't be done.
pub async fn failure(lang: Lang, title: &str, description: String) -> Embed {
    said_by(lang, ":error:", DANGER, title, description).await
}

/// What was asked to be shown.
pub async fn info(lang: Lang, title: &str, description: String) -> Embed {
    said_by(lang, ":info:", INFO, title, description).await
}

async fn said_by(lang: Lang, emoji: &str, color: u32, title: &str, description: String) -> Embed {
    let emoji = Emojis::of_discord().await.draw(emoji);
    Embed {
        title: format!("{emoji} {title}"),
        description: Some(description),
        color,
        footer: Some(said(lang, "x11_embeds_footer_assistant")),
        ..Embed::default()
    }
}
