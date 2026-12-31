//! The message that sends the member to the voice, with its buttons.
// Bot: captchaService.ts, `sendVoiceChallenge`.
use super::{
    buttons::{FALLBACK, REPEAT, START},
    line, wait_behind,
};
use crate::captcha::{Captcha, chosen};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use discord_shared::screens::panels::PRIMARY;
use entities_protection::captcha_session::Model as Session;
use guild_moderation::bot_texts::said;

/// `None` once the server has no voice channel for it any more.
pub fn shown(captcha: &Captcha<'_>, session: &Session) -> Option<Message> {
    let (lang, settings) = (captcha.lang, captcha.settings);
    let channel_id = chosen(settings.captcha_voice_channel_id.as_ref())?;
    let waiting = line::length(captcha.guild_id());
    let wait_line = if waiting > 0 {
        let seconds = wait_behind(settings, waiting).to_string();
        let values = [("waiting", &*waiting.to_string()), ("seconds", &seconds)];
        said(lang, "x7_captcha_voice_wait_line", &values)
    } else {
        String::new()
    };
    let member = format!("<@{}>", session.user_id);
    let values = [
        ("member", member.as_str()),
        ("channel", channel_id),
        ("length", &session.code.len().to_string()),
        ("minutes", &settings.captcha_timeout_minutes.to_string()),
        ("waitLine", &wait_line),
    ];
    let embed = Embed {
        title: said(lang, "x7_captcha_voice_title", &[]),
        description: Some(said(lang, "x7_captcha_voice_description", &values)),
        color: PRIMARY,
        footer: Some(said(lang, "x7_captcha_voice_footer", &[])),
        ..Embed::default()
    };
    let named = |style, id: &str, key: &str| Button::new(style, id, said(lang, key, &[]));
    let buttons = vec![
        named(Style::Primary, START, "x7_captcha_button_ready").with_emoji("🎧"),
        named(Style::Secondary, REPEAT, "x7_captcha_button_repeat").with_emoji("🔁"),
        named(Style::Secondary, FALLBACK, "x7_captcha_button_fallback"),
    ];
    Some(Message::embed(embed).with_components(vec![Component::buttons(buttons)]))
}
