//! What the bot answers about the profile of the bot.
use runique::prelude::*;

use super::OwnBot;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Answer {
    /// `false` without the Plus offer: then there is no `config`.
    pub(super) allowed: Option<bool>,
    pub(super) config: Option<Config>,
    pub(super) is_running: bool,
    pub(super) own_bot: Option<OwnBot>,
    pub(super) hide_branding: bool,
}

/// What Discord says of a token.
#[derive(Deserialize)]
pub(super) struct Tried {
    pub(super) valid: bool,
    pub(super) error: Option<String>,
    pub(super) bot: Option<FoundBot>,
}

#[derive(Deserialize)]
pub(super) struct FoundBot {
    pub(super) id: String,
    pub(super) username: String,
}

/// What the bot answers to a change.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Changed {
    /// The parts of the profile Discord refused.
    pub(super) profile_errors: Vec<String>,
    pub(super) dashboard_url: Option<String>,
    pub(super) verified: bool,
    pub(super) checks: Option<Checks>,
    pub(super) config: Option<Config>,
}

/// Which records of the domain are there.
#[derive(Deserialize)]
pub(super) struct Checks {
    pub(super) txt: bool,
    pub(super) pointing: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Config {
    pub(super) enabled: bool,
    pub(super) is_running: bool,
    pub(super) last_error: Option<String>,
    pub(super) secrets_unreadable: bool,
    /// Masked by the bot, as is the secret.
    pub(super) bot_token: Option<String>,
    pub(super) bot_client_id: Option<String>,
    pub(super) bot_client_secret: Option<String>,
    pub(super) bot_name: Option<String>,
    pub(super) bot_avatar_url: Option<String>,
    pub(super) bot_banner_url: Option<String>,
    pub(super) bot_bio: Option<String>,
    pub(super) bot_status: Option<String>,
    pub(super) activity_type: Option<String>,
    pub(super) activity_text: Option<String>,
    pub(super) activity_url: Option<String>,
    pub(super) custom_dashboard_url: Option<String>,
    pub(super) custom_domain_verified_at: Option<String>,
    pub(super) custom_domain_only: bool,
    pub(super) domain: Option<Domain>,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Domain {
    /// `None`: this instance offers no domain of one's own.
    target: Option<String>,
    verification: Option<Record>,
    redirect_uri: Option<String>,
    pub(super) active: bool,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(default)]
struct Record {
    name: String,
    value: String,
}
