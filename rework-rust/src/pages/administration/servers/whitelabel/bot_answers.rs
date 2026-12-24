//! What the bot answers about the bots under another name.
use runique::prelude::*;

use super::page_content::BotState;
use pages_core::dashboard::shared::{forms::form_choices::Choice, writing::translated_texts::text};

#[derive(Deserialize)]
pub(super) struct Instances {
    pub(super) instances: Vec<Instance>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Instance {
    pub(super) id: String,
    pub(super) slug: String,
    pub(super) name: String,
    pub(super) enabled: bool,
    pub(super) dashboard_url: Option<String>,
    pub(super) api_port: Option<i64>,
    pub(super) brand_color: String,
    pub(super) brand_logo_url: Option<String>,
    pub(super) max_guilds: i64,
    pub(super) guild_count: i64,
    pub(super) custom_bot: Option<CustomBot>,
}

/// A server's own bot, set from the page of its identity.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CustomBot {
    guild_id: String,
    guild_name: Option<String>,
    is_running: bool,
    last_error: Option<String>,
    pub(super) domain: Option<String>,
    /// It serves the server: Kotbo left it.
    pub(super) switched: bool,
}

#[derive(Deserialize)]
pub(super) struct Details {
    pub(super) instance: Detailed,
}

/// Its secrets come masked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Detailed {
    pub(super) id: String,
    pub(super) slug: String,
    pub(super) name: String,
    pub(super) discord_client_id: String,
    pub(super) discord_token: String,
    pub(super) dashboard_url: Option<String>,
    pub(super) owner_id: String,
    pub(super) max_guilds: i64,
    pub(super) guilds: Vec<Served>,
}

#[derive(Deserialize)]
pub(super) struct Served {
    pub(super) id: String,
}

/// Every server the bot is on.
#[derive(Deserialize)]
pub(super) struct Servers {
    pub(super) guilds: Vec<Choice>,
}

impl CustomBot {
    pub(super) fn server(&self) -> &str {
        self.guild_name.as_deref().unwrap_or(&self.guild_id)
    }

    /// `En ligne · sert le serveur`.
    pub(super) fn state(&self) -> BotState {
        let error = self.last_error.clone().filter(|error| !error.is_empty());
        let state = if error.is_some() {
            "cns_wl_failing"
        } else if self.is_running {
            "cns_wl_online"
        } else {
            "cns_wl_stopped"
        };
        let served = if self.switched {
            "cns_wl_serves"
        } else {
            "cns_wl_kotbo_there"
        };
        BotState {
            label: format!("{} · {}", text(state), text(served)),
            error,
        }
    }
}
