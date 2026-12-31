//! What the screens write of an item: its type, its numbers, its enchantments, the level
//! it asks. The bag, the shop and their sheets write them the same way.
use runique::prelude::serde_json::Value;

use discord_game_screens::{GameIcons, Seat};
use entities_games::rpg_item::Model as Item;
use guild_adventures::workshop::enchantments::known;

/// `🔥 Embrasement II`: the bot names the enchantments in French whatever the language.
/// Empty for one the game doesn't know.
pub fn enchantment_name(enchantment: &Value) -> String {
    let Some(known) = enchantment["id"].as_str().and_then(known) else {
        return String::new();
    };
    let tier = match enchantment["tier"].as_i64() {
        Some(3..) => "III",
        Some(2) => "II",
        _ => "I",
    };
    format!("{} {} {tier}", known.emoji, known.name)
}

/// Several enchantments on one line.
pub fn enchantment_names(enchantments: &[Value], between: &str) -> String {
    let names: Vec<String> = enchantments.iter().map(enchantment_name).collect();
    names.join(between)
}

/// `⚔️ Épée` followed by `forged` when the copy was.
pub fn named(item: &Item, upgrade: i32, forged: impl Fn(i32) -> String) -> String {
    let upgrade = if upgrade > 0 {
        forged(upgrade)
    } else {
        String::new()
    };
    format!("{} {}{upgrade}", item.emoji, item.name)
}

pub trait ItemTexts {
    /// A text that holds one number.
    fn said_number(&self, text: &str, name: &str, number: i32) -> String;

    fn kind_label(&self, kind: &str) -> String;

    /// The icon of its rarity, then its type.
    fn rarity_and_kind(&self, item: &Item) -> String;

    /// What it adds, on one line; empty when it adds nothing.
    fn numbers_of(&self, item: &Item) -> String;
}

impl ItemTexts for Seat<'_> {
    fn said_number(&self, text: &str, name: &str, number: i32) -> String {
        self.said_with(text, &[(name, &number.to_string())])
    }

    fn kind_label(&self, kind: &str) -> String {
        self.said(match kind {
            "WEAPON" => "rpg_shop_type_weapon",
            "ARMOR" => "rpg_shop_type_armor",
            "ACCESSORY" => "rpg_shop_type_accessory",
            "POTION" => "rpg_shop_type_potion",
            "MATERIAL" => "rpg_shop_type_material",
            "SCROLL" => "rpg_shop_type_scroll",
            "QUEST" => "rpg_shop_type_quest",
            other => return other.to_string(),
        })
    }

    fn rarity_and_kind(&self, item: &Item) -> String {
        let rarity = self.emojis.rarity(&item.rarity);
        format!("{rarity} {}", self.kind_label(&item.kind))
    }

    fn numbers_of(&self, item: &Item) -> String {
        let added = |icon: &str, number: i32| {
            (number != 0).then(|| format!("{} +{number}", self.emojis.icon(icon)))
        };
        let healing = (item.hp_restore != 0).then(|| {
            let healed = self.said_number("rpg_item_restores_hp", "hp", item.hp_restore);
            format!("{} {healed}", self.emojis.icon("rpgHp"))
        });
        let numbers = [
            added("rpgAtk", item.atk_bonus),
            added("rpgDef", item.def_bonus),
            added("rpgSpd", item.spd_bonus),
            added("rpgHp", item.hp_bonus),
            healing,
            added("rpgEnergy", item.energy_restore),
        ];
        let numbers: Vec<String> = numbers.into_iter().flatten().collect();
        numbers.join("  ")
    }
}
