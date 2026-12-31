//! What the enchantments are called, where they go and what putting one costs
//! (`rpgEnchantments.ts`). What they give is in `guild_rpg`. The bot names them in French
//! whatever the language.
use guild_progression::players::slots::Slot;

pub struct Enchantment {
    pub id: &'static str,
    pub emoji: &'static str,
    pub name: &'static str,
    /// At its first tier.
    pub description: &'static str,
    /// The families of slots that take it.
    pub slots: &'static [Slot],
    /// In coins, for each tier.
    pub price: i32,
}

/// The price goes with how rare the enchantment is.
const COMMON: i32 = 250;
const UNCOMMON: i32 = 500;
const RARE: i32 = 1_000;
const EPIC: i32 = 2_000;

static ENCHANTMENTS: [Enchantment; 9] = [
    Enchantment {
        id: "flame",
        emoji: "🔥",
        name: "Embrasement",
        description: "+6 % de dégâts par palier.",
        slots: &[Slot::Weapon],
        price: UNCOMMON,
    },
    Enchantment {
        id: "keen",
        emoji: "🗡️",
        name: "Tranchant",
        description: "+4 % de chances de coup critique par palier.",
        slots: &[Slot::Weapon, Slot::Accessory],
        price: UNCOMMON,
    },
    Enchantment {
        id: "sunder",
        emoji: "🪓",
        name: "Brise-Armure",
        description: "Ignore 7 % de la défense adverse par palier.",
        slots: &[Slot::Weapon],
        price: RARE,
    },
    Enchantment {
        id: "vampiric",
        emoji: "🩸",
        name: "Vampirisme",
        description: "Rend 5 % des dégâts infligés en PV par palier.",
        slots: &[Slot::Weapon],
        price: EPIC,
    },
    Enchantment {
        id: "bulwark",
        emoji: "🛡️",
        name: "Rempart",
        description: "+6 % de défense par palier.",
        slots: &[Slot::Armor],
        price: UNCOMMON,
    },
    Enchantment {
        id: "vitality",
        emoji: "❤️",
        name: "Vitalité",
        description: "+5 % de PV maximum par palier.",
        slots: &[Slot::Armor, Slot::Accessory],
        price: UNCOMMON,
    },
    Enchantment {
        id: "thorns",
        emoji: "🌵",
        name: "Épines",
        description: "Renvoie 8 % des dégâts subis à l'attaquant par palier.",
        slots: &[Slot::Armor],
        price: RARE,
    },
    Enchantment {
        id: "warding",
        emoji: "✨",
        name: "Sauvegarde",
        description: "Annule 3 % des dégâts subis par palier.",
        slots: &[Slot::Armor],
        price: EPIC,
    },
    Enchantment {
        id: "swiftness",
        emoji: "🌪️",
        name: "Célérité",
        description: "+4 % de vitesse par palier.",
        slots: &[Slot::Accessory, Slot::Weapon],
        price: COMMON,
    },
];

/// `None` for one the game doesn't know, or no longer.
pub fn known(id: &str) -> Option<&'static Enchantment> {
    ENCHANTMENTS.iter().find(|enchantment| enchantment.id == id)
}

/// How many enchantments an item of this rarity takes.
pub fn capacity(rarity: &str) -> usize {
    match rarity {
        "RARE" | "EPIC" => 2,
        "LEGENDARY" => 3,
        _ => 1,
    }
}
