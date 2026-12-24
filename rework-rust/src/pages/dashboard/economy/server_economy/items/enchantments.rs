//! The enchantments of an item.
use runique::prelude::*;

/// What a scroll puts on a piece of equipment (`RPG_ENCHANTMENTS` of
/// `@kotbo/contracts`): the names of its texts, and of the kinds it goes on.
pub(super) struct Enchantment {
    pub(super) id: &'static str,
    pub(super) emoji: &'static str,
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) slots: &'static [&'static str],
}

pub(super) const HIGHEST_TIER: i64 = 3;

pub(super) const ENCHANTMENTS: [Enchantment; 9] = [
    Enchantment {
        id: "flame",
        emoji: "🔥",
        name: "eco_enchant_flame",
        description: "eco_enchant_flame_desc",
        slots: &["ecx_item_weapon"],
    },
    Enchantment {
        id: "keen",
        emoji: "🗡️",
        name: "eco_enchant_keen",
        description: "eco_enchant_keen_desc",
        slots: &["ecx_item_weapon", "ecx_item_accessory"],
    },
    Enchantment {
        id: "sunder",
        emoji: "🪓",
        name: "eco_enchant_sunder",
        description: "eco_enchant_sunder_desc",
        slots: &["ecx_item_weapon"],
    },
    Enchantment {
        id: "vampiric",
        emoji: "🩸",
        name: "eco_enchant_vampiric",
        description: "eco_enchant_vampiric_desc",
        slots: &["ecx_item_weapon"],
    },
    Enchantment {
        id: "bulwark",
        emoji: "🛡️",
        name: "eco_enchant_bulwark",
        description: "eco_enchant_bulwark_desc",
        slots: &["ecx_item_armor"],
    },
    Enchantment {
        id: "vitality",
        emoji: "❤️",
        name: "eco_enchant_vitality",
        description: "eco_enchant_vitality_desc",
        slots: &["ecx_item_armor", "ecx_item_accessory"],
    },
    Enchantment {
        id: "thorns",
        emoji: "🌵",
        name: "eco_enchant_thorns",
        description: "eco_enchant_thorns_desc",
        slots: &["ecx_item_armor"],
    },
    Enchantment {
        id: "warding",
        emoji: "✨",
        name: "eco_enchant_warding",
        description: "eco_enchant_warding_desc",
        slots: &["ecx_item_armor"],
    },
    Enchantment {
        id: "swiftness",
        emoji: "🌪️",
        name: "eco_enchant_swiftness",
        description: "eco_enchant_swiftness_desc",
        slots: &["ecx_item_accessory", "ecx_item_weapon"],
    },
];

#[derive(Serialize)]
pub(super) struct EnchantmentChoice {
    pub(super) id: &'static str,
    pub(super) label: String,
    pub(super) description: String,
    pub(super) slots: String,
    pub(super) picked: bool,
}
