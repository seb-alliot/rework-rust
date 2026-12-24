//! What the bot answers about the fishes.
use runique::prelude::*;

use super::RARITIES;
use crate::prizes::Prize;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

const SHIPPED: &str = "DEFAULT";

/// `/economy/fish`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) species: Vec<Fish>,
    pub(super) rewards: Vec<Reward>,
    pub(super) rarity_weights: HashMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Fish {
    /// What its addresses hold.
    pub(super) key: String,
    pub(super) name: String,
    pub(super) emoji: String,
    pub(super) rarity: String,
    pub(super) value: i64,
    pub(super) xp: i64,
    pub(super) enabled: bool,
    scope: String,
    pub(super) overrides_default: bool,
    pub(super) caught: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reward {
    /// A rarity, or `COMPLETE` for the whole book.
    pub(super) tier: String,
    coin_reward: i64,
    xp_reward: i64,
    pub(super) clan_points: i64,
    item_name: Option<String>,
    role_id: Option<String>,
    title_id: Option<String>,
    pub(super) title_name: Option<String>,
    /// Whether the server chose it.
    pub(super) custom: bool,
}

impl Fish {
    pub(super) fn is_shipped(&self) -> bool {
        self.scope == SHIPPED
    }

    pub(super) fn origin(&self) -> &'static str {
        match (self.is_shipped(), self.overrides_default) {
            (true, _) => "eco_fish_scope_default",
            (false, true) => "eco_fish_scope_override",
            (false, false) => "eco_fish_scope_guild",
        }
    }
}

impl Reward {
    pub(super) fn name(&self) -> String {
        match RARITIES.iter().find(|(id, _)| *id == self.tier) {
            Some((_, name)) => text_with("eco_fish_tier_rarity", &[("rarity", &text(name))]),
            None => text("eco_fish_tier_complete"),
        }
    }

    pub(super) fn prize(&self) -> Prize {
        Prize {
            coins: self.coin_reward,
            xp: self.xp_reward,
            item: self.item_name.clone(),
            title: self.title_id.clone(),
            role: self.role_id.clone(),
        }
    }
}
