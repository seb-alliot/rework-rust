//! What a member is choosing in the panel. The TypeScript bot opens it, from the menu of a
//! message, and leaves in Redis what the message holds.
// Bot: emojiBanPanel.ts, with the same key and the same fields.
use runique::{
    prelude::{AEngine, Deserialize, Serialize},
    translation::Lang,
};

use base_redis::shared_with_bot::{forget_key, keep, kept_as};

/// From the last choice.
const KEPT_SECONDS: u64 = 15 * 60;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// One of the kinds of `EmojiBanRule`.
    pub kind: String,
    pub key: String,
    pub name: String,
    pub icon_url: Option<String>,
    /// How the panel shows it.
    pub display: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub guild_id: String,
    /// `fr` or `en`.
    locale: String,
    pub invoker_id: String,
    pub items: Vec<Item>,
    /// The places of those still without a sanction.
    pub queue: Vec<usize>,
    /// What was done of the others.
    pub results: Vec<String>,
}

impl Session {
    pub fn lang(&self) -> Lang {
        if self.locale == "fr" {
            Lang::Fr
        } else {
            Lang::En
        }
    }
}

fn key_of(token: &str) -> String {
    format!("automod:emoji-ban-panel:{token}")
}

/// `None` once it expired.
pub async fn read(engine: &AEngine, token: &str) -> Option<Session> {
    kept_as(engine, &key_of(token)).await
}

pub async fn write(engine: &AEngine, token: &str, session: &Session) {
    keep(engine, &key_of(token), session, KEPT_SECONDS).await;
}

pub async fn end(engine: &AEngine, token: &str) {
    forget_key(engine, &key_of(token)).await;
}
