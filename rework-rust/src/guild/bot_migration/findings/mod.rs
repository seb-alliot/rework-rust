//! What a scan finds on the server, and what Kotbo writes when the staff ticks it.
pub mod by_name;
pub mod of_bots;
pub mod roles;

use runique::prelude::*;

use crate::bots::profiles::{LevelingProfile, TicketProfile};
use base_discord::server_content::server::{Channel, Role};
use entities_servers::guild;
use roles::{LevelRole, StaffRole};

#[derive(Serialize)]
pub struct Finding {
    /// What the page ticks it by.
    pub key: String,
    pub feature: &'static str,
    pub title: String,
    pub detail: String,
    /// What Kotbo will write; `None` when it is only told.
    pub action: Option<String>,
    /// The channels and the roles concerned, for the staff to check.
    pub entities: Vec<Entity>,
    /// What was read in the messages, as it will be written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Payload>,
    #[serde(skip)]
    pub work: Option<Work>,
}

/// What to write for a finding which has no payload.
pub enum Work {
    /// A setting of the server that takes the channel.
    Setting(guild::Column, String),
    Levels(&'static LevelingProfile),
    Tickets(&'static TicketProfile),
    LevelRoles(Vec<LevelRole>),
    Staff(Vec<StaffRole>),
    MemberRole(String),
}

#[derive(Serialize)]
pub struct Entity {
    id: String,
    name: String,
}

impl From<&Channel> for Entity {
    fn from(channel: &Channel) -> Self {
        Self {
            id: channel.id.clone(),
            name: channel.name.clone(),
        }
    }
}

impl From<&Role> for Entity {
    fn from(role: &Role) -> Self {
        Self {
            id: role.id.clone(),
            name: role.name.clone(),
        }
    }
}

#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Payload {
    Welcome {
        channel_id: String,
        message: String,
    },
    Rules {
        channel_id: String,
        articles: Vec<Article>,
    },
    TicketPanel(TicketPanel),
    ReactionRoles {
        channel_id: String,
        title: String,
        options: Vec<RoleChoice>,
    },
}

#[derive(Serialize)]
pub struct Article {
    pub emoji: Option<String>,
    pub title: String,
    pub description: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TicketPanel {
    pub channel_id: String,
    pub title: String,
    pub description: String,
    pub button_text: String,
    pub color: Option<String>,
    /// `BUTTONS` or `DROPDOWN`.
    pub embed_type: &'static str,
    pub types: Vec<TicketSubject>,
}

#[derive(Serialize)]
pub struct TicketSubject {
    pub id: String,
    pub label: String,
    pub description: String,
    pub emoji: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleChoice {
    pub emoji: String,
    pub label: String,
    pub role_id: String,
}
