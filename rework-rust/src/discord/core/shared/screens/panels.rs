//! The panels the commands answer with (`kotboContainer` and `errorContainer` of
//! `apps/bot/src/utils/embeds.ts`).
use base_discord::{
    requests::messages::{
        Message,
        components::{Accessory, Component, Text},
    },
    server_content::emojis::Emojis,
};

pub const PRIMARY: u32 = 0x5865f2;
pub const SUCCESS: u32 = 0x57f287;
pub const DARK: u32 = 0x2b2d31;
pub const DANGER: u32 = 0xed4245;
pub const WARNING: u32 = 0xfee75c;
pub const PINK: u32 = 0xeb459e;

pub struct Panel {
    pub color: u32,
    pub title: String,
    /// The address of the picture beside the title.
    pub picture: Option<String>,
    pub parts: Vec<Component>,
    pub footer: String,
}

impl Panel {
    pub fn drawn(self, emojis: &Emojis) -> Message {
        let title = format!("### {}", self.title);
        let mut parts = vec![match self.picture {
            Some(url) => Component::section(vec![Text::new(title)], Accessory::thumbnail(url)),
            None => Component::text(title),
        }];
        parts.extend(self.parts);
        parts.push(Component::separator(false));
        let logo = emojis.draw(":kotbo:");
        parts.push(Component::text(format!(
            "-# {logo} Kotbo · {}",
            self.footer
        )));
        Message::components(vec![Component::container(Some(self.color), parts)])
    }
}

/// Why nothing was done.
pub fn refusal(emojis: &Emojis, title: &str, reason: &str) -> Message {
    in_short(emojis, ":error:", DANGER, title, reason)
}

/// What was asked is done.
pub fn done(emojis: &Emojis, title: &str, text: &str) -> Message {
    in_short(emojis, ":success:", SUCCESS, title, text)
}

/// What the member should know, without anything done.
pub fn notice(emojis: &Emojis, title: &str, text: &str) -> Message {
    in_short(emojis, ":info:", PRIMARY, title, text)
}

fn in_short(emojis: &Emojis, emoji: &str, color: u32, title: &str, text: &str) -> Message {
    let emoji = emojis.draw(emoji);
    let text = Component::text(format!("{emoji} **{title}**\n{text}"));
    Message::components(vec![Component::container(Some(color), vec![text])])
}
