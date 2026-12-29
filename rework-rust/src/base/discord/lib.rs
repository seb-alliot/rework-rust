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

    /// Whether what was written is at fault: an empty message, a wrong field.
    pub fn is_about_content(&self) -> bool {
        const EMPTY: u32 = 50006;
        const WRONG_FIELD: u32 = 50035;
        matches!(self.code, Some(EMPTY | WRONG_FIELD))
    }

    /// Its reason, then a line for each part it refuses, as discord.js words them.
    pub fn in_full(&self) -> String {
        let mut lines: Vec<String> = self.said.iter().cloned().collect();
        if let Some(details) = &self.details {
            add_details(&mut lines, "", details);
        }
        if lines.is_empty() {
            return self.to_string();
        }
        lines.join("\n")
    }
}

fn add_details(lines: &mut Vec<String>, place: &str, said: &Value) {
    if let (Some(code), Some(message)) = (said["code"].as_str(), said["message"].as_str()) {
        let line = if place.is_empty() {
            format!("{code}: {message}")
        } else {
            format!("{place}[{code}]: {message}")
        };
        lines.push(line);
        return;
    }
    if let Some(errors) = said["_errors"].as_array() {
        for error in errors {
            add_details(lines, place, error);
        }
        return;
    }
    for (name, inside) in said.as_object().into_iter().flatten() {
        let place = if place.is_empty() {
            name.clone()
        } else if name.bytes().all(|byte| byte.is_ascii_digit()) {
            format!("{place}[{name}]")
        } else {
            format!("{place}.{name}")
        };
        add_details(lines, &place, inside);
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
