//! The items of the game, as the bot answers them, and the lists that offer them.
use runique::prelude::*;

use crate::dashboard::shared::{
    forms::form_choices::Choice, writing::translated_texts::without_custom_emoji,
};

/// `/economy/items`: those every server has, and its own.
#[derive(Deserialize)]
pub struct Items {
    pub items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    /// `None` for those every server has, which can't be changed.
    pub guild_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub emoji: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub atk_bonus: i64,
    #[serde(default)]
    pub def_bonus: i64,
    #[serde(default)]
    pub spd_bonus: i64,
    #[serde(default)]
    pub hp_bonus: i64,
    #[serde(default)]
    pub hp_restore: i64,
    #[serde(default)]
    pub energy_restore: i64,
    #[serde(default)]
    pub level_xp_reward: i64,
    #[serde(default)]
    pub clan_points_reward: i64,
    #[serde(default)]
    pub raid_assault_bonus: i64,
    pub price: i64,
    #[serde(default = "default_true")]
    pub purchasable: bool,
    #[serde(default = "default_true")]
    pub black_market_eligible: bool,
    #[serde(default = "default_true")]
    pub salvageable: bool,
    #[serde(default)]
    pub rarity: String,
    #[serde(default)]
    pub level_required: i64,
    pub enchant_id: Option<String>,
    pub enchant_tier: Option<i64>,
}

fn default_true() -> bool {
    true
}

impl Item {
    fn label(&self) -> String {
        format!("{} {}", without_custom_emoji(&self.emoji), self.name)
            .trim()
            .to_owned()
    }
}

/// The items `items` as a form offers them. Two of the same name happen.
pub fn choices(items: &[Item]) -> Vec<Choice> {
    items
        .iter()
        .map(|item| Choice {
            id: item.id.clone(),
            name: item.label(),
        })
        .collect()
}

/// An item picked by its name, as the loot and the recipes keep it.
#[derive(Serialize)]
pub struct NamedItem {
    name: String,
    label: String,
    emoji: String,
}

/// `items`, once each name: that of the server goes before the one every server
/// has. `saved`: the names already picked, kept even when their item is gone.
pub fn by_name<'a>(
    items: impl Iterator<Item = &'a Item>,
    saved: impl Iterator<Item = &'a str>,
) -> Vec<NamedItem> {
    let mut kept: Vec<&Item> = Vec::new();
    for item in items {
        match kept.iter_mut().find(|other| other.name == item.name) {
            Some(other) if item.guild_id.is_some() => *other = item,
            Some(_) => {}
            None => kept.push(item),
        }
    }
    let mut named: Vec<_> = kept
        .into_iter()
        .map(|item| NamedItem {
            name: item.name.clone(),
            label: item.label(),
            emoji: item.emoji.clone(),
        })
        .collect();
    for name in saved {
        if !named.iter().any(|item| item.name == name) {
            named.push(NamedItem {
                name: name.to_owned(),
                label: name.to_owned(),
                emoji: String::new(),
            });
        }
    }
    named
}
