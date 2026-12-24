//! What the bot answers about the players.
use runique::prelude::*;

/// `/economy/players`, as the bot answers it, the best first.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) players: Vec<Player>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Player {
    pub(super) user_id: String,
    username: String,
    display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) level: i64,
    pub(super) xp: i64,
    pub(super) balance: i64,
    pub(super) health: i64,
    pub(super) max_health: i64,
    pub(super) energy: i64,
    pub(super) attack: i64,
    pub(super) defense: i64,
    pub(super) speed: i64,
    pub(super) skill_points: i64,
    pub(super) stat_points: i64,
    pub(super) weapon: Option<Worn>,
    pub(super) armor: Option<Worn>,
    #[serde(default)]
    pub(super) accessories: Vec<Worn>,
    #[serde(default)]
    pub(super) bag_size: i64,
    pub(super) is_traveling: bool,
    pub(super) travel_destination: Option<String>,
    pub(super) rpg_guild: Option<Worn>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Worn {
    pub(super) name: String,
    pub(super) emoji: Option<String>,
    #[serde(default)]
    pub(super) atk_bonus: i64,
    #[serde(default)]
    pub(super) def_bonus: i64,
}

/// `/economy/players/{id}/inventory`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Inventory {
    pub(super) inventory: Vec<Held>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Held {
    pub(super) item_id: String,
    pub(super) quantity: i64,
    pub(super) equipped: bool,
    #[serde(default)]
    pub(super) upgrade: i64,
    pub(super) item: HeldItem,
}

#[derive(Deserialize)]
pub(super) struct HeldItem {
    pub(super) name: String,
    #[serde(default)]
    pub(super) emoji: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
}

impl Player {
    pub(super) fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.username)
    }

    /// `search`: in lower case.
    pub(super) fn matches(&self, search: &str) -> bool {
        self.user_id.contains(search)
            || self.username.to_lowercase().contains(search)
            || self.name().to_lowercase().contains(search)
    }
}
