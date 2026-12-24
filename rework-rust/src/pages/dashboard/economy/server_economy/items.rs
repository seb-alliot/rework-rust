//! The items of the game: what they do, what they cost, and the form of those
//! of the server.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::Known;
use crate::pages::dashboard::economy::{
    difficulties::{Difficulties, Effect, Preview, Scale},
    game_items::{Item, Items},
};
use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces},
    emojis::Emojis,
    form_choices::SelectOption,
    translated_texts::{number, text, text_with},
};

/// The kinds of items: what the bot calls them, what the filters and the form do.
const KINDS: [(&str, &str, &str, &str); 7] = [
    ("WEAPON", "🗡️", "eco_items_filter_weapon", "ecx_item_weapon"),
    ("ARMOR", "🦺", "eco_items_filter_armor", "ecx_item_armor"),
    (
        "ACCESSORY",
        "💍",
        "eco_items_filter_accessory",
        "ecx_item_accessory",
    ),
    ("POTION", "🧪", "eco_items_filter_potion", "ecx_item_potion"),
    (
        "MATERIAL",
        "⚒️",
        "eco_items_filter_material",
        "ecx_item_material",
    ),
    ("SCROLL", "🔮", "eco_items_filter_scroll", "ecx_item_scroll"),
    ("QUEST", "🔑", "eco_items_filter_quest", "ecx_item_quest"),
];

const RARITIES: [(&str, &str); 5] = [
    (COMMON, "eco_rarity_common"),
    ("UNCOMMON", "eco_rarity_uncommon"),
    ("RARE", "eco_rarity_rare"),
    ("EPIC", "eco_rarity_epic"),
    ("LEGENDARY", "eco_rarity_legendary"),
];
const COMMON: &str = "COMMON";

/// What a scroll puts on a piece of equipment (`RPG_ENCHANTMENTS` of
/// `@kotbo/contracts`): the names of its texts, and of the kinds it goes on.
struct Enchantment {
    id: &'static str,
    emoji: &'static str,
    name: &'static str,
    description: &'static str,
    slots: &'static [&'static str],
}

const HIGHEST_TIER: i64 = 3;
const ENCHANTMENTS: [Enchantment; 9] = [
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
pub struct ItemsTab {
    /// `None` when the bot doesn't answer.
    list: Option<List>,
    form: Option<ItemForm>,
    /// The address with what is listed, once the form is closed.
    closes_to: String,
    adds: String,
    difficulty: Difficulties,
}

#[derive(Serialize)]
struct List {
    /// Only the kinds the server has.
    filters: Vec<Filter>,
    items: Vec<Card>,
}

#[derive(Serialize)]
struct Filter {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Card {
    name: String,
    emoji: Vec<Piece>,
    kind: String,
    description: String,
    marks: Vec<Mark>,
    /// The module that gives its reward is off: it isn't sold.
    is_locked: bool,
    price: String,
    /// `None` for those every server has.
    own: Option<Own>,
}

#[derive(Serialize)]
struct Own {
    edit: String,
    delete: String,
}

#[derive(Serialize)]
struct Mark {
    icon: &'static str,
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct ItemForm {
    title: String,
    /// Where it is sent.
    saves: String,
    name: String,
    description: String,
    emoji: String,
    kind: String,
    kinds: Vec<SelectOption>,
    price_label: String,
    price: i64,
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

#[derive(Serialize)]
struct EnchantmentChoice {
    id: &'static str,
    label: String,
    description: String,
    slots: String,
    picked: bool,
}

fn rarity_name(rarity: &str) -> String {
    RARITIES
        .iter()
        .find(|(id, _)| *id == rarity)
        .map_or_else(|| rarity.to_owned(), |(_, name)| text(name))
}

/// `weapon, accessory`, in the language of the visitor.
fn kinds_named(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| text(name).to_lowercase())
        .collect::<Vec<_>>()
        .join(", ")
}

impl ItemsTab {
    pub fn of(known: &Known, answer: Option<Items>) -> Self {
        let items = answer.map(|answer| answer.items);
        let edited = known.asked.edit.as_deref().and_then(|id| {
            let own = |item: &&Item| item.id == id && item.guild_id.is_some();
            items.as_ref()?.iter().find(own)
        });
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        Self {
            form: is_written.then(|| ItemForm::of(edited, known)),
            closes_to: known.listing(""),
            adds: known.listing("new=1"),
            difficulty: difficulties(known),
            list: items.map(|items| List::of(&items, known)),
        }
    }
}

impl List {
    fn of(items: &[Item], known: &Known) -> Self {
        let kinds = KINDS
            .iter()
            .filter(|(id, ..)| items.iter().any(|item| item.kind == *id));
        let asked = known.asked.kind.as_deref();
        // A kind that is gone leads to every item.
        let open = asked.filter(|asked| kinds.clone().any(|(id, ..)| id == asked));
        let mut filters = vec![Filter {
            label: text("eco_bestiary_filter_all"),
            href: known.address.to_owned(),
            active: open.is_none(),
        }];
        filters.extend(kinds.map(|(id, _, label, _)| Filter {
            label: text(label),
            href: format!("{}?kind={id}", known.address),
            active: open == Some(*id),
        }));
        Self {
            filters,
            items: items
                .iter()
                .filter(|item| open.is_none_or(|open| item.kind == open))
                .map(|item| Card::of(item, known))
                .collect(),
        }
    }
}

impl Card {
    fn of(item: &Item, known: &Known) -> Self {
        let config = known.config;
        Self {
            name: item.name.clone(),
            emoji: pieces(&item.emoji),
            kind: item.kind.clone(),
            description: item.description.clone(),
            marks: marks(item),
            is_locked: (item.level_xp_reward > 0 && !config.leveling_enabled)
                || (item.clan_points_reward > 0
                    && !(config.clans_enabled && config.clan_points_from_rpg))
                || (item.raid_assault_bonus > 0 && !config.raid_enabled),
            price: number(item.price),
            own: item
                .guild_id
                .as_ref()
                .filter(|_| known.may_manage)
                .map(|_| Own {
                    edit: known.listing(&format!("edit={}", item.id)),
                    delete: format!("{}/items/{}/delete", known.home, item.id),
                }),
        }
    }
}

fn marks(item: &Item) -> Vec<Mark> {
    let mut marks = Vec::new();
    let mut mark = |icon, label, tone| marks.push(Mark { icon, label, tone });
    let with = |name: &str, key: &str, value: i64| text_with(name, &[(key, &number(value))]);
    // Those of an accessory may take away.
    for (value, icon, name, tone) in [
        (item.atk_bonus, "zap", "ATK", "danger"),
        (item.def_bonus, "shield", "DEF", "primary"),
        (item.spd_bonus, "activity", "SPD", "warning"),
    ] {
        if value != 0 {
            mark(icon, format!("{name} {value:+}"), tone);
        }
    }
    if item.hp_bonus != 0 {
        let label = with("eco_item_hp_bonus_badge", "hp", item.hp_bonus);
        mark("heart", label, "success");
    }
    if item.level_required > 0 {
        let label = with("eco_item_level_badge", "level", item.level_required);
        mark("", label, "neutral");
    }
    if !matches!(item.rarity.as_str(), "" | COMMON) {
        mark("", rarity_name(&item.rarity), "primary");
    }
    if !item.purchasable {
        mark("", text("eco_item_not_sold_badge"), "neutral");
    }
    if item.hp_restore != 0 {
        mark("heart", format!("HP {:+}", item.hp_restore), "success");
    }
    if item.energy_restore != 0 {
        let label = with("eco_item_energy_bonus_badge", "energy", item.energy_restore);
        mark("zap", label, "warning");
    }
    if item.level_xp_reward != 0 {
        let label = format!("XP +{}", number(item.level_xp_reward));
        mark("star", label, "primary");
    }
    if item.clan_points_reward != 0 {
        let label = with(
            "eco_item_clan_points_badge",
            "points",
            item.clan_points_reward,
        );
        mark("flag", label, "primary");
    }
    if item.raid_assault_bonus != 0 {
        let label = with(
            "eco_item_raid_assaults_badge",
            "assaults",
            item.raid_assault_bonus,
        );
        mark("crown", label, "warning");
    }
    marks
}

/// What a level of the shop says before it is applied.
pub const DIFFICULTY: Preview = Preview {
    apply: "eco_bestiary_difficulty_confirm_apply",
    explains: "eco_shop_difficulty_confirm_desc",
    count: "eco_shop_difficulty_confirm_count",
    row: "eco_difficulty_preview_price",
    protected: "eco_difficulty_protected_items",
    applied: "api_ok_apply_rpg_shop_difficulty",
    untouched: Some("eco_shop_difficulty_toast_catalog_only"),
};

fn difficulties(known: &Known) -> Difficulties {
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
    fn of(edited: Option<&Item>, known: &Known) -> Self {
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
            emojis: super::emojis(known),
        }
    }
}

/// The bot writes zero for what isn't sent, even what the form had no reason to
/// show: a weapon with a speed bonus, a reward of a module that is off.
pub fn kept(item: &Item) -> Value {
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
