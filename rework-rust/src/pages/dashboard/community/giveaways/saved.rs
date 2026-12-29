//! What the bot answers about the contests of a server.
use runique::prelude::serde_json::Value as Json;
use runique::{prelude::*, serde::de::IgnoredAny};

/// `/giveaways`. `can_manage` is true for a role the settings let run the
/// contests, whatever the member may do in the dashboard.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contests {
    #[serde(default)]
    pub giveaways: Vec<Contest>,
    #[serde(default)]
    pub can_manage: Json,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contest {
    pub id: String,
    pub channel_id: String,
    pub prize: String,
    pub description: Option<String>,
    pub winner_count: i64,
    pub ends_at: DateTime<Utc>,
    pub ended: bool,
    #[serde(default)]
    pub validation_status: String,
    /// Only counted.
    #[serde(default)]
    pub participants: Vec<IgnoredAny>,
    #[serde(default)]
    pub ignore_bonuses: bool,
    #[serde(default)]
    pub winner_profiles: Vec<Profile>,
    /// Drawn, and waiting for the staff to validate them.
    #[serde(default)]
    pub pending_winner_profiles: Vec<Profile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub user_id: String,
    pub username: Option<String>,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

/// `/giveaways/{id}/participants`: who entered, and who may enter none.
#[derive(Deserialize)]
pub struct Members {
    #[serde(default)]
    pub participants: Vec<Profile>,
    #[serde(default)]
    pub blocked: Vec<Profile>,
}

/// `/giveaways/config`: the settings of the server, the look and the texts the
/// bot has without them, and the words it writes itself in the announcement,
/// in the language of the server.
#[derive(Deserialize)]
pub struct SavedSettings {
    #[serde(default)]
    pub config: Json,
    #[serde(default)]
    pub defaults: Json,
    #[serde(default)]
    pub labels: Json,
}

/// `/giveaways/templates`. Kept as the bot sends them: the script sends one
/// back whole when it renames it.
#[derive(Deserialize)]
pub struct Templates {
    #[serde(default)]
    pub templates: Vec<Json>,
}

/// What the list says of a template.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub id: String,
    pub name: String,
    pub prize: String,
    pub winner_count: i64,
    pub duration_minutes: i64,
    pub channel_id: Option<String>,
    #[serde(default)]
    pub ignore_bonuses: Option<bool>,
    /// The saved settings it was made with.
    #[serde(default)]
    pub preset_id: Option<String>,
}

/// `/giveaways/config/presets`: the settings saved under a name.
#[derive(Deserialize)]
pub struct Presets {
    #[serde(default)]
    pub presets: Vec<Json>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub updated_at: DateTime<Utc>,
}

/// `/giveaways/items`: the items of the game a contest may give.
#[derive(Deserialize)]
pub struct Items {
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub emoji: Option<String>,
}
