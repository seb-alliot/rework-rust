//! The form of an item of the server.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    KINDS, RARITIES,
    enchantments::{ENCHANTMENTS, EnchantmentChoice, HIGHEST_TIER},
    kinds_named,
};
use crate::Known;
use page_difficulties::{Difficulties, Effect, Scale};
use pages_core::dashboard::{
    economy::game_items::Item,
    shared::{
        discord::emojis::Emojis,
        forms::form_choices::SelectOption,
        writing::translated_texts::{text, text_with},
    },
};

pub(super) const COMMON: &str = "COMMON";

#[derive(Serialize)]
pub(super) struct ItemForm {
    title: String,
    /// Where it is sent.
    saves: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) emoji: String,
    pub(super) kind: String,
    kinds: Vec<SelectOption>,
    price_label: String,
    pub(super) price: i64,
    rarities: Vec<SelectOption>,
    level: i64,
    is_sold: bool,
    is_in_black_market: bool,
    /// Its rewards then decide whether the black market sells it.
    is_new: bool,
    is_salvageable: bool,
    attack: i64,
    defense: i64,
    speed: i64,
    health: i64,
    heals: i64,
    energy: i64,
    /// `None` when neither module is on.
    rewards: Option<Rewards>,
    enchantments: Vec<EnchantmentChoice>,
    tier: i64,
    highest_tier: i64,
    tier_hint: String,
    emojis: Option<Emojis>,
}

#[derive(Serialize)]
struct Rewards {
    level_xp: Option<i64>,
    clan_points: Option<i64>,
    /// The clans don't take the points of the game.
    is_bridge_off: bool,
    raid_assaults: Option<i64>,
    raid_hint: String,
}

pub(super) fn difficulties(known: &Known) -> Difficulties {
    Difficulties::of(
        Scale {
            address: format!("{}/items/difficulty", known.home),
            saved: &known.config.shop_difficulty,
            advised: None,
            advice: String::new(),
        },
        |level| Effect {
            effect: match level.prices {
                0 => text("eco_difficulty_untouched_prices"),
                change => text_with(
                    "eco_shop_difficulty_price",
                    &[("delta", &format!("{change:+} %"))],
                ),
            },
            changes: Vec::new(),
            question: text_with(
                "eco_shop_difficulty_confirm_title",
                &[("difficulty", &text(level.name).to_lowercase())],
            ),
        },
    )
}

impl ItemForm {
    pub(super) fn of(edited: Option<&Item>, known: &Known) -> Self {
        let config = known.config;
        let kind = edited.map_or("POTION", |item| &item.kind);
        let rarity = edited.map_or(COMMON, |item| &item.rarity);
        let saved = |read: fn(&Item) -> i64| edited.map_or(0, read);
        let is = |read: fn(&Item) -> bool| edited.is_none_or(read);
        let enchantment = edited.and_then(|item| item.enchant_id.as_deref());
        Self {
            title: text(if edited.is_some() {
                "eco_modal_edit_item"
            } else {
                "eco_modal_create_item"
            }),
            saves: format!(
                "{}/items/save/{}",
                known.home,
                edited.map_or("new", |item| &item.id)
            ),
            name: edited.map(|item| item.name.clone()).unwrap_or_default(),
            description: edited
                .map(|item| item.description.clone())
                .unwrap_or_default(),
            emoji: edited.map_or_else(|| "📦".to_owned(), |item| item.emoji.clone()),
            kinds: KINDS
                .into_iter()
                .map(|(id, emoji, _, name)| SelectOption {
                    value: id.to_owned(),
                    label: format!("{emoji} {id} ({})", text(name)),
                    picked: id == kind,
                })
                .collect(),
            kind: kind.to_owned(),
            price_label: text_with("eco_item_price", &[("currency", &config.currency_name)]),
            price: edited.map_or(10, |item| item.price),
            rarities: RARITIES
                .into_iter()
                .map(|(id, name)| SelectOption::of(id, name, id == rarity))
                .collect(),
            level: saved(|item| item.level_required),
            is_sold: is(|item| item.purchasable),
            is_in_black_market: is(|item| item.black_market_eligible),
            is_new: edited.is_none(),
            is_salvageable: is(|item| item.salvageable),
            attack: saved(|item| item.atk_bonus),
            defense: saved(|item| item.def_bonus),
            speed: saved(|item| item.spd_bonus),
            health: saved(|item| item.hp_bonus),
            heals: saved(|item| item.hp_restore),
            energy: saved(|item| item.energy_restore),
            rewards: (config.leveling_enabled || config.clans_enabled).then(|| Rewards {
                level_xp: config
                    .leveling_enabled
                    .then(|| saved(|item| item.level_xp_reward)),
                clan_points: config
                    .clans_enabled
                    .then(|| saved(|item| item.clan_points_reward)),
                is_bridge_off: !config.clan_points_from_rpg,
                // Drunk during a raid only.
                raid_assaults: config
                    .raid_enabled
                    .then(|| saved(|item| item.raid_assault_bonus)),
                raid_hint: text_with(
                    "eco_item_raid_assaults_hint",
                    &[("max", &config.raid_bought_assaults_max.to_string())],
                ),
            }),
            enchantments: ENCHANTMENTS
                .iter()
                .map(|entry| EnchantmentChoice {
                    id: entry.id,
                    label: format!("{} {}", entry.emoji, text(entry.name)),
                    description: text(entry.description),
                    slots: text_with(
                        "eco_item_enchant_slots",
                        &[("slots", &kinds_named(entry.slots))],
                    ),
                    picked: enchantment == Some(entry.id),
                })
                .collect(),
            tier: edited
                .and_then(|item| item.enchant_tier)
                .unwrap_or(1)
                .clamp(1, HIGHEST_TIER),
            highest_tier: HIGHEST_TIER,
            tier_hint: text_with(
                "eco_item_enchant_tier_hint",
                &[("max", &HIGHEST_TIER.to_string())],
            ),
            emojis: crate::emojis(known),
        }
    }
}

/// The bot writes zero for what isn't sent, even what the form had no reason to
/// show: a weapon with a speed bonus, a reward of a module that is off.
pub fn item_without_zeros(item: &Item) -> Value {
    json!({
        "atkBonus": item.atk_bonus,
        "defBonus": item.def_bonus,
        "spdBonus": item.spd_bonus,
        "hpBonus": item.hp_bonus,
        "hpRestore": item.hp_restore,
        "energyRestore": item.energy_restore,
        "levelXpReward": item.level_xp_reward,
        "clanPointsReward": item.clan_points_reward,
        "raidAssaultBonus": item.raid_assault_bonus,
        "enchantId": item.enchant_id,
        "enchantTier": item.enchant_tier,
    })
}
