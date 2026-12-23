//! Discord, asked through its REST API.
pub mod api;
pub mod bot_rights;
pub mod changes;
pub mod channels;
pub mod emojis;
pub mod followed_channels;
pub mod identities;
pub mod messages;
pub mod oauth;
pub mod permissions;
pub mod presence_status;
pub mod present_members;
pub mod recent;
pub mod roles;
pub mod scheduled_events;
pub mod server;

use std::fmt;

#[derive(Debug)]
pub enum DiscordError {
    /// Discord said no: a wrong code, a revoked token.
    Refused(u16),
    /// Discord is down, limits us, or answered something else.
    Unavailable(String),
}

impl fmt::Display for DiscordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(status) => write!(f, "demande refusée ({status})"),
            Self::Unavailable(reason) => write!(f, "indisponible ({reason})"),
        }
    }
}

impl std::error::Error for DiscordError {}

impl From<reqwest::Error> for DiscordError {
    fn from(error: reqwest::Error) -> Self {
        Self::Unavailable(error.without_url().to_string())
    }
}
