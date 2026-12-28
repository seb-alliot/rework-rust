//! The objects the step `economy-shop` offers to sell: what the bot saves of each, but
//! for its price, which the member may change.
use crate::server_language::ServerLanguage;

pub struct ShopItem {
    pub key: &'static str,
    pub emoji: &'static str,
    pub kind: &'static str,
    pub rarity: &'static str,
    pub price: i32,
    pub effect: Effect,
    pub is_usual: bool,
}

/// What it gives to who uses it.
#[derive(Clone, Copy)]
pub enum Effect {
    Health(i32),
    Energy(i32),
    Experience(i32),
    None,
}

// Only a potion is drunk: the experience of any other kind would be saved as zero.
pub static ITEMS: [ShopItem; 4] = [
    ShopItem {
        key: "potion",
        emoji: "🧪",
        kind: "POTION",
        rarity: "COMMON",
        price: 120,
        effect: Effect::Health(50),
        is_usual: true,
    },
    ShopItem {
        key: "energy",
        emoji: "⚡",
        kind: "POTION",
        rarity: "UNCOMMON",
        price: 200,
        effect: Effect::Energy(40),
        is_usual: true,
    },
    ShopItem {
        key: "xp-boost",
        emoji: "📘",
        kind: "POTION",
        rarity: "RARE",
        price: 350,
        effect: Effect::Experience(500),
        is_usual: true,
    },
    ShopItem {
        key: "trophy",
        emoji: "🏆",
        kind: "ACCESSORY",
        rarity: "RARE",
        price: 1000,
        effect: Effect::None,
        is_usual: false,
    },
];

impl ShopItem {
    /// Its name and its description: what the members will read.
    pub fn written(&self, language: ServerLanguage) -> (String, String) {
        let name = match self.key {
            "xp-boost" => "bot_shop_xp".to_owned(),
            key => format!("bot_shop_{key}"),
        };
        let description = language.text(&format!("{name}_desc"));
        (language.text(&name), description)
    }
}
