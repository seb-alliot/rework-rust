//! The embeds of the bot, by what they say (`apps/bot/src/utils/embeds.ts`).
use runique::translation::Lang;

use super::language::said;
use base_discord::{requests::messages::Embed, server_content::emojis::Emojis};

const SUCCESS: u32 = 0x57f287;

/// What was asked is done.
pub async fn success(lang: Lang, title: &str, description: String) -> Embed {
    let emoji = Emojis::of_discord().await.draw(":success:");
    Embed {
        title: format!("{emoji} {title}"),
        description: Some(description),
        color: SUCCESS,
        footer: Some(said(lang, "x11_embeds_footer_assistant")),
        ..Embed::default()
    }
}
