//! Whether a member is online, under the words Discord and the bot use.
use runique::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PresenceStatus {
    Online,
    Idle,
    #[serde(rename = "dnd")]
    DoNotDisturb,
    Offline,
    /// No longer on the server.
    Left,
}

impl PresenceStatus {
    /// The status the bot writes as `word`.
    pub fn named(word: &str) -> Option<Self> {
        match word {
            "online" => Some(Self::Online),
            "idle" => Some(Self::Idle),
            "dnd" => Some(Self::DoNotDisturb),
            "offline" => Some(Self::Offline),
            "left" => Some(Self::Left),
            _ => None,
        }
    }
}
