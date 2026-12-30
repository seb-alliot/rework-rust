//! The confessions and their replies, from the form of a member to the removal: what the
//! bot does of them on Discord (`confessionService.ts`).
//!
//! Who wrote one is told to nobody but an administrator who asks, and to a private log
//! when the server shows it. No line of the logs here names a member.
mod channels;
mod number_lock;
mod private_messages;
mod removal;
mod replies;
mod replies_switch;
mod reply_thread;
mod reports;
mod reveals;
mod review;
mod rules;
mod sending;
mod shown;
mod targets;

use runique::{aliases::AEngine, translation::Lang};

use base_writing::format::filled;

pub use removal::{Removal, remove};
pub use replies::reply;
pub use replies_switch::set_replies_open;
pub use reports::{Reported, report};
pub use reveals::{Author, reveal};
pub use review::{Decision, review};
pub use rules::{LONGEST_TEXT, NotSent};
pub use sending::{Draft, Sent, send};
pub use targets::{Found, Kind, Target, find, numbered};

/// Where it happens.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    /// The language of the server.
    pub lang: Lang,
}

fn said(lang: Lang, name: &str) -> String {
    lang.get(&format!("bot.{name}")).into_owned()
}

/// [`said`], each `{key}` replaced by its value.
fn said_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(said(lang, name), |said, (key, value)| {
        filled(said, key, value)
    })
}

fn message_url(guild_id: &str, channel_id: &str, message_id: &str) -> String {
    format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
}
