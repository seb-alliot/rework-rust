//! What the bot answers about the emojis refused.
use runique::prelude::*;

/// `/emoji-bans`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    #[serde(default)]
    pub(super) rules: Vec<Rule>,
    #[serde(default)]
    pub(super) max_rules: u32,
    #[serde(default)]
    pub(super) jail_configured: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Rule {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) key: String,
    pub(super) name: Option<String>,
    pub(super) icon_url: Option<String>,
    pub(super) action: String,
    pub(super) duration_min: Option<i64>,
}

#[derive(Deserialize)]
pub(super) struct Servers {
    #[serde(default)]
    pub(super) servers: Vec<Server>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Server {
    pub(super) guild_id: String,
    pub(super) name: String,
    pub(super) icon_url: Option<String>,
    #[serde(default)]
    pub(super) kotbo_present: bool,
}

/// `/emoji-bans/sources/{id}`.
#[derive(Deserialize)]
pub(super) struct Assets {
    #[serde(default)]
    pub(super) emojis: Vec<Asset>,
    #[serde(default)]
    pub(super) stickers: Vec<Asset>,
}

#[derive(Deserialize)]
pub(super) struct Asset {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) url: String,
}
