//! What the bot found of another bot.
use runique::prelude::*;

use formulaires::bot_migration::FoundId;

/// What was found on the server. Also read by the setup (`onboarding/steps/migration.rs`).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Plan {
    pub(super) bots: Vec<Bot>,
    pub(super) findings: Vec<Finding>,
    pub(super) manual_steps: Vec<ManualStep>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Bot {
    pub(super) id: String,
    pub(super) username: String,
    pub(super) label: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) covers: Vec<String>,
    pub(super) active_features: Vec<ActiveFeature>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ActiveFeature {
    pub(super) feature: String,
    pub(super) evidence: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Finding {
    pub(super) key: String,
    pub(super) feature: String,
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) action: Option<String>,
    pub(super) entities: Vec<Entity>,
    pub(super) payload: Option<Payload>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Entity {
    pub(super) id: String,
    pub(super) name: String,
}

/// What was read in the server's messages, as it will be written.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Payload {
    Welcome {
        message: String,
    },
    Rules {
        articles: Vec<Article>,
    },
    #[serde(rename_all = "camelCase")]
    TicketPanel {
        title: String,
        description: String,
        button_text: String,
        color: Option<String>,
        types: Vec<TicketType>,
    },
    ReactionRoles {
        title: String,
        options: Vec<RoleOption>,
    },
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Article {
    pub(super) emoji: Option<String>,
    pub(super) title: String,
    pub(super) description: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct TicketType {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) description: String,
    pub(super) emoji: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct RoleOption {
    pub(super) emoji: String,
    pub(super) label: String,
    pub(super) role_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ManualStep {
    pub(super) feature: String,
    pub(super) label: String,
    pub(super) why: String,
}

/// The channels and the roles of the server an export names.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Inspected {
    pub(super) candidates: Vec<FoundId>,
}
