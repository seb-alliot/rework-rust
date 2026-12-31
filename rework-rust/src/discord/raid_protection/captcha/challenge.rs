//! The message that shows a challenge, in the channel of the captcha.
use runique::prelude::tracing;

use super::{Captcha, keypad, picture, sessions};
use base_discord::{
    DiscordError,
    requests::{
        attached_files::AttachedFile,
        messages::{Embed, Message, post},
    },
    server_content::channels,
};
use discord_shared::{failures::Failed, panels::PRIMARY};
use entities_protection::captcha_session::Model as Session;
use guild_moderation::bot_texts::said;

/// As the embed names the picture attached to its message.
pub const PICTURE: &str = "attachment://captcha.png";

/// Posts the challenge of the session, and keeps where it is.
pub async fn send(captcha: &Captcha<'_>, session: &Session) -> Result<(), Failed> {
    let Some(channel_id) = captcha.channel_id() else {
        return Ok(());
    };
    let picture = picture::of_code(captcha, &session.code).await?;
    let shown = match session.mode.as_str() {
        sessions::KEYPAD => keypad::shown(captcha, session, None),
        _ => to_type(captcha, session),
    };
    let message = Message {
        content: Some(format!("<@{}>", session.user_id)),
        files: vec![AttachedFile {
            name: "captcha.png".to_string(),
            content: picture,
        }],
        ..shown
    };
    let guild_id = captcha.guild_id();
    match post_in(guild_id, channel_id, &message).await {
        Ok(Some(message_id)) => {
            sessions::set_message(captcha.db(), &session.id, Some(message_id)).await?;
        }
        Ok(None) => tracing::warn!(guild_id, channel_id, "salon du captcha introuvable"),
        Err(error) => tracing::warn!(%error, guild_id, channel_id, "captcha non posté"),
    }
    Ok(())
}

async fn post_in(
    guild_id: &str,
    channel_id: &str,
    message: &Message,
) -> Result<Option<String>, DiscordError> {
    match channels::to_write_in(guild_id, channel_id).await? {
        Some(channel) => Ok(Some(post(&channel.id, message).await?)),
        None => Ok(None),
    }
}

/// The code is typed in the channel.
fn to_type(captcha: &Captcha<'_>, session: &Session) -> Message {
    let (lang, settings) = (captcha.lang, captcha.settings);
    let values = [
        ("member", format!("<@{}>", session.user_id)),
        ("length", session.code.len().to_string()),
        ("minutes", settings.captcha_timeout_minutes.to_string()),
        ("attempts", settings.captcha_max_attempts.to_string()),
    ];
    let values = values
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    Message::embed(Embed {
        title: said(lang, "x7_captcha_image_title", &[]),
        description: Some(said(lang, "x7_captcha_image_description", &values)),
        color: PRIMARY,
        image: Some(PICTURE.to_string()),
        footer: Some(said(lang, "x7_captcha_image_footer", &[])),
        ..Embed::default()
    })
}
