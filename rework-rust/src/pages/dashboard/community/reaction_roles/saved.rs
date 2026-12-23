//! What the bot answers about the menus of roles.
use std::collections::HashMap;

use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

/// `GET …/reaction-roles`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MenusAnswer {
    pub menus: Vec<Menu>,
    /// None when the bot couldn't reach the server.
    pub bot_role_access: Option<BotRoleAccess>,
    /// The members who have each role of the menus.
    pub member_counts: HashMap<String, i64>,
    /// `ok`, `missing` or `unknown`, by menu: whether its message is still on Discord.
    pub message_statuses: HashMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Menu {
    pub id: String,
    pub channel_id: String,
    pub message_id: Option<String>,
    pub title: String,
    /// `toggle`, `add_only` or `exclusive`.
    pub button_mode: Option<String>,
    pub description: Option<String>,
    pub show_counts: Option<bool>,
    pub embed_color: Option<String>,
    /// A list of `MenuOption`, unless it was damaged.
    pub options: Json,
}

/// A button of a menu.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MenuOption {
    pub emoji: Option<String>,
    pub label: Option<String>,
    pub role_id: Option<String>,
    /// Its own `toggle` or `add_only`; none follows the menu.
    pub mode: Option<String>,
    /// None is grey.
    pub style: Option<String>,
}

impl Menu {
    /// Its buttons; None when what is saved isn't a list.
    pub fn buttons(&self) -> Option<Vec<MenuOption>> {
        let saved = self.options.as_array()?;
        let read = |button: &Json| MenuOption::deserialize(button).unwrap_or_default();
        Some(saved.iter().map(read).collect())
    }
}

/// What the bot may give in the server.
#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct BotRoleAccess {
    pub can_manage_roles: bool,
    /// The place of its highest role.
    pub top_position: i64,
}

/// `GET …/reaction-roles/presets/{key}`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct PresetAnswer {
    pub preset: Option<Preset>,
}

/// A menu ready to publish. Nothing of it exists yet.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Preset {
    pub title: String,
    pub button_mode: Option<String>,
    pub options: Vec<PresetOption>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PresetOption {
    pub label: String,
    pub role_id: String,
    /// The role the server lacks: made when the menu is published.
    pub new_role: Option<NewRole>,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(default)]
pub struct NewRole {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
}
