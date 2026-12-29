//! What `guild_automod::emoji_bans` answers about the emojis refused.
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
