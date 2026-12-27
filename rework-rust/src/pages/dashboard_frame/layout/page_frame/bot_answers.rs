//! What the bot answers about the server and the member.
use runique::prelude::*;

use super::{Paired, Server, image_url};
use guild_core::{access::Access, user::views::OpenGuild};
use tools::{
    page::page_links::home_of,
    writing::translated_texts::{text, text_with},
};

/// What the pages read of the server's state (`guild::state`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub guild_name: String,
    pub plan: String,
    pub(super) trial_ends_at: Option<DateTime<Utc>>,
    pub module_states: HashMap<String, bool>,
    pub feature_access: HashMap<String, Rights>,
    pub modules: Vec<ModuleState>,
    pub sidebar_favorites: Vec<String>,
    pub is_staff_server: bool,
    /// The last changes, those the member may read.
    #[serde(default)]
    pub audit_trail: Vec<AuditEntry>,
    #[serde(flatten)]
    pub rules: RulesSettings,
    pub(super) member: Option<Member>,
}

/// A change of the server, from the dashboard or from Discord.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub user: String,
    pub action: String,
    pub module: String,
    /// `discord` or `dashboard`.
    pub source: String,
    pub date_iso: Option<DateTime<Utc>>,
}

/// Where the rules are published, and what accepting them does; an empty id is
/// none.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesSettings {
    pub config_channel_id: String,
    pub regulation_channel_id: String,
    pub regulation_role_id: Option<String>,
    pub regulation_verification_enabled: bool,
    pub regulation_lock_enabled: bool,
}

impl Overview {
    /// Whether the server turned the module off: the bot then closes its API.
    pub fn is_off(&self, module: &str) -> bool {
        self.module_states.get(module) == Some(&false)
    }

    pub fn may_view(&self, section: &str) -> bool {
        self.rights(section).is_some_and(|rights| rights.can_view)
    }

    pub fn may_configure(&self, section: &str) -> bool {
        self.rights(section)
            .is_some_and(|rights| rights.can_configure)
    }

    pub fn may_moderate(&self, section: &str) -> bool {
        self.rights(section)
            .is_some_and(|rights| rights.can_moderate)
    }

    pub fn may_delete(&self, section: &str) -> bool {
        self.rights(section).is_some_and(|rights| rights.can_delete)
    }

    /// Whether the member settles what the others wrote in `section`: whoever
    /// moderates does, unless the section takes it from them.
    pub fn may_settle(&self, section: &str, access: Access) -> bool {
        access.can_manage_settings()
            || self
                .rights(section)
                .map_or(access.can_moderate(), |rights| rights.can_moderate)
    }

    /// Whether the member makes transcripts of the logs, as the bot decides it.
    pub fn may_transcribe(&self, access: Access) -> bool {
        access.can_manage_settings() || self.may_moderate("logs") || self.may_configure("logs")
    }

    /// A module the server doesn't list is on.
    pub fn is_on(&self, module: &str) -> bool {
        let listed = self.modules.iter().find(|each| each.id == module);
        listed.is_none_or(ModuleState::is_on)
    }

    fn rights(&self, section: &str) -> Option<&Rights> {
        self.feature_access.get(section)
    }
}

/// A module, as `guild::state::catalog` lists it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleState {
    pub id: String,
    status: String,
    pub category: String,
    pub icon: String,
    /// Can't be turned off.
    pub is_fixed: bool,
    pub requires: Vec<String>,
    pub dependents: Vec<String>,
    /// The modules it waits for.
    pub blocked_by: Vec<String>,
    pub locked_by_plan: bool,
    pub required_plan: Option<String>,
    pub settings_path: Option<String>,
}

impl ModuleState {
    pub fn is_on(&self) -> bool {
        self.status == "active"
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rights {
    pub can_view: bool,
    #[serde(default)]
    pub can_configure: bool,
    #[serde(default)]
    pub can_moderate: bool,
    #[serde(default)]
    pub can_delete: bool,
}

#[derive(Deserialize)]
pub(super) struct Member {
    roles: Vec<Role>,
}

#[derive(Deserialize)]
struct Role {
    name: String,
    position: i64,
    managed: bool,
}

/// The servers to switch to.
pub(super) struct Servers {
    pub(super) list: Vec<Server>,
    pub(super) paired: Option<Paired>,
    pub(super) sees_billing: bool,
}

impl Servers {
    pub(super) fn among(guilds: &[OpenGuild], id: &str) -> Self {
        let here = guilds.iter().find(|guild| guild.id == id);
        let paired = here
            .and_then(|here| here.paired_guild_id.as_deref())
            .and_then(|paired| guilds.iter().find(|guild| guild.id == paired))
            .map(|paired| Paired {
                label: text(if paired.is_staff_server {
                    "navbar_staff_server"
                } else {
                    "navbar_main_server"
                }),
                title: text_with("nav_switch_to_paired", &[("name", paired.name)]),
                href: home_of(paired.id),
            });
        Self {
            list: guilds
                .iter()
                .map(|guild| Server {
                    id: guild.id.to_string(),
                    name: guild.name.to_string(),
                    icon_url: image_url("icons", guild.id, guild.icon),
                    href: home_of(guild.id),
                    current: guild.id == id,
                })
                .collect(),
            paired,
            sees_billing: here.is_some_and(|here| here.billing_access),
        }
    }
}

impl Member {
    pub(super) fn highest_role(&self) -> Option<&str> {
        self.roles
            .iter()
            .filter(|role| !role.managed && role.name != "@everyone")
            .max_by_key(|role| role.position)
            .map(|role| role.name.as_str())
    }
}
