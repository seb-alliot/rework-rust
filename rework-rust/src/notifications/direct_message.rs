//! A notification written to the member by this server itself, for who needs to
//! know whether it arrived: the bot, asked to, doesn't say.
// Bot: notifyService.ts, `buildSingleDm`.
use runique::{aliases::ADb, prelude::tracing};

use super::sending::{PrivateMessage, Severity};
use base_discord::{
    Refusal,
    requests::messages::{
        Message,
        components::{Button, Component, Style},
        tell,
    },
    server_content::{emojis::Emojis, server},
};
use base_writing::sent_values::cut_text;
use guild_core::language;

const LONGEST_TITLE: usize = 250;
const LONGEST_MESSAGE: usize = 3500;
/// What the bot knows the button stopping a family under.
const MUTE: &str = "notif:mute:";

impl Severity {
    fn color(self) -> u32 {
        match self {
            Self::Info => 0x5865f2,
            Self::Success => 0x57f287,
            Self::Warning => 0xfee75c,
            Self::Error | Self::Critical => 0xed4245,
        }
    }

    fn emoji(self) -> &'static str {
        match self {
            Self::Info => "ℹ️",
            Self::Success => "✅",
            Self::Warning => "⚠️",
            Self::Error => "❌",
            Self::Critical => "🚨",
        }
    }
}

/// Whether the member got it: one closed to private messages didn't.
pub(super) async fn write_to_member(db: &ADb, message: &PrivateMessage) -> bool {
    match write_or_why(db, message).await {
        Ok(()) => true,
        Err(refusal) => {
            tracing::debug!(%refusal, "message privé refusé");
            false
        }
    }
}

/// Fails with why Discord refused it.
pub(super) async fn write_or_why(db: &ADb, message: &PrivateMessage) -> Result<(), Refusal> {
    let guild_id = message.guild_id.as_str();
    let lang = language::chosen(db, guild_id).await;
    let server = server::server(guild_id).await.ok();
    let name = server
        .as_deref()
        .and_then(Option::as_ref)
        .map_or(guild_id, |server| server.name.as_str());

    let title = if starts_with_emoji(&message.title) {
        message.title.clone()
    } else {
        format!("{} {}", message.severity.emoji(), message.title)
    };
    let body = match cut_text(&message.message, LONGEST_MESSAGE) {
        "" => "\u{200b}",
        body => body,
    };
    let mut parts = vec![
        Component::text(format!("### {}", cut_text(&title, LONGEST_TITLE))),
        Component::text(body),
    ];
    let mut buttons = Vec::new();
    if let Some(link) = &message.link {
        buttons.push(Button::link(link.as_str(), lang.get("bot.ntf_open")));
    }
    buttons.extend(message.buttons.iter().map(|button| {
        let style = match button.style {
            "SUCCESS" => Style::Success,
            "DANGER" => Style::Danger,
            "PRIMARY" => Style::Primary,
            _ => Style::Secondary,
        };
        Button::new(style, button.custom_id.as_str(), button.label.as_str())
    }));
    if !message.kind.mandatory {
        let mute = format!("{MUTE}{}", message.kind.category);
        buttons.push(Button::new(
            Style::Secondary,
            mute,
            lang.get("bot.ntf_mute"),
        ));
    }
    if !buttons.is_empty() {
        parts.push(Component::buttons(buttons));
    }
    parts.push(Component::separator(false));
    let footer = lang.get("bot.ntf_footer").replace("{guild}", name);
    let logo = Emojis::of_discord().await.draw(":kotbo:");
    parts.push(Component::text(format!("-# {logo} Kotbo · {footer}")));

    let written = Message::components(vec![Component::container(
        Some(message.severity.color()),
        parts,
    )]);
    let sent_from = lang.get("bot.y3_patch_sent_from").replace("{server}", name);
    tell(&message.user_id, written, &sent_from).await?;
    Ok(())
}

/// Whether the title already opens with a picture of its own.
fn starts_with_emoji(title: &str) -> bool {
    title.chars().next().is_some_and(|first| {
        matches!(first,
            '\u{a9}' | '\u{ae}' | '\u{203c}' | '\u{2049}' | '\u{2122}' | '\u{2139}'
            | '\u{2194}'..='\u{21aa}' | '\u{231a}'..='\u{23ff}' | '\u{25aa}'..='\u{27bf}'
            | '\u{2934}'..='\u{2b55}' | '\u{1f000}'..='\u{1faff}')
    })
}
