//! Discord, asked through its REST API.

pub mod custom_bots;
pub mod member_widgets;
pub mod members;
pub mod requests;
pub mod rights;
pub mod server_content;

use std::fmt;

use runique::prelude::serde_json::Value;

#[derive(Clone, Debug)]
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

/// Why Discord didn't do something, for those who tell the reasons apart.
#[derive(Clone, Debug)]
pub struct Refusal {
    pub error: DiscordError,
    /// The number Discord gives the reason, when it gave one.
    pub code: Option<u32>,
    /// Its reason in English, when it gave one.
    pub said: Option<String>,
    /// What it says of each part of the request.
    pub details: Option<Box<Value>>,
}

impl Refusal {
    /// Whether the member takes no private message from the bot.
    pub fn is_closed_to_messages(&self) -> bool {
        const CANNOT_MESSAGE: u32 = 50007;
        self.code == Some(CANNOT_MESSAGE)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(f, "{}, code {code}", self.error),
            None => self.error.fmt(f),
        }
    }
}

impl std::error::Error for Refusal {}

impl From<DiscordError> for Refusal {
    fn from(error: DiscordError) -> Self {
        Self {
            error,
            code: None,
            said: None,
            details: None,
        }
    }
}

impl From<Refusal> for DiscordError {
    fn from(refusal: Refusal) -> Self {
        refusal.error
    }
}

impl From<reqwest::Error> for DiscordError {
    fn from(error: reqwest::Error) -> Self {
        Self::Unavailable(error.without_url().to_string())
    }
}
