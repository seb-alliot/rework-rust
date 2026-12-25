//! An item of the game: `/economy/items/save/{item_id}`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/items`
//! (`guild::economy::item_changes::save_item`).
use std::ops::RangeInclusive;

use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use crate::formulaires::{bad_request, wrong_saying};
use base::common::web::{
    response::Failure,
    sent_values::{clamped, number, text},
};
use entities_games::rpg_item::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, Toggle, Words},
    describe,
};

const KINDS: [&str; 7] = [
    "WEAPON",
    "ARMOR",
    "ACCESSORY",
    "POTION",
    "MATERIAL",
    "SCROLL",
    "QUEST",
];
const WORN: [&str; 3] = ["WEAPON", "ARMOR", "ACCESSORY"];
const DRUNK: &str = "POTION";
const SCROLL: &str = "SCROLL";
const RARITIES: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY"];
/// What a scroll may lay on an item, and the highest step of each.
// Shared: packages/contracts, `RPG_ENCHANTMENTS`.
const ENCHANTMENTS: [&str; 9] = [
    "flame",
    "keen",
    "sunder",
    "vampiric",
    "bulwark",
    "vitality",
    "thorns",
    "warding",
    "swiftness",
];
const HIGHEST_STEP: i32 = 3;
const USUAL_EMOJI: &str = "📦";

const STATISTIC: RangeInclusive<i32> = 0..=10_000;
const LEVEL: RangeInclusive<i32> = 0..=1_000;
const LEVEL_XP: RangeInclusive<i32> = 0..=1_000_000;
const CLAN_POINTS: RangeInclusive<i32> = 0..=100_000;
const RAID_ASSAULTS: RangeInclusive<i32> = 0..=20;

#[form(
    schema = rpg_item,
    fields = [
        name, kind, description, rarity, price, enchant_id, enchant_tier, emoji, level_required,
        purchasable, atk_bonus, def_bonus, spd_bonus, hp_bonus, hp_restore, energy_restore,
        level_xp_reward, clan_points_reward, raid_assault_bonus, black_market_eligible, salvageable
    ]
)]
pub struct Item;

/// What its kind doesn't show isn't sent.
impl PageForm for Item {
    const NAME: &'static str = "item_details";
    const FIELDS: &'static [Field] = &[
        ("name", Words),
        ("description", Words),
        ("emoji", Words),
        ("type", Words),
        ("price", Number),
        ("rarity", Words),
        ("levelRequired", Number),
        ("purchasable", Toggle),
        ("atkBonus", Number),
        ("defBonus", Number),
        ("spdBonus", Number),
        ("hpBonus", Number),
        ("enchantId", Words),
        ("enchantTier", Number),
        ("hpRestore", Number),
        ("energyRestore", Number),
        ("levelXpReward", Number),
        ("clanPointsReward", Number),
        ("raidAssaultBonus", Number),
        ("blackMarketEligible", Toggle),
        ("salvageable", Toggle),
    ];
    const SENT_AS: &'static [(&'static str, &'static str)] = &[("kind", "type")];
}

impl RuniqueForm for Item {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl Item {
    /// An item as it was sent, and its price.
    pub fn read(sent: &Value) -> Result<(ActiveModel, f64), Failure> {
        let field = |name: &str| sent.get(name);
        let name = text(field("name"));
        let kind = field("type").and_then(Value::as_str).unwrap_or_default();
        let price = field("price").filter(|price| !price.is_null());
        if name.is_empty() || kind.is_empty() || price.is_none() {
            return Err(bad_request("api.item_fields_missing"));
        }
        check_known(kind, &KINDS, "api.item_kind_unknown")?;
        // Discord refuses a menu whose option has no description: the whole shop
        // would stop opening.
        let description = text(field("description"));
        if description.is_empty() {
            return Err(bad_request("api.item_description_missing"));
        }
        let rarity = field("rarity").map(|rarity| rarity.as_str().unwrap_or_default());
        if let Some(rarity) = rarity {
            check_known(rarity, &RARITIES, "api.item_rarity_unknown")?;
        }
        // A negative price would pay the buyer.
        let price = number(price)
            .filter(|price| *price >= 0.0)
            .ok_or_else(|| bad_request("api.item_price_invalid"))?;
        let enchantment = field("enchantId").and_then(Value::as_str);
        let enchantment = enchantment.filter(|id| !id.is_empty());
        if kind == SCROLL && enchantment.is_none() {
            return Err(bad_request("api.item_scroll_empty"));
        }
        if let Some(id) = enchantment {
            check_known(id, &ENCHANTMENTS, "api.item_enchantment_unknown")?;
        }

        // Only a potion is drunk, only a piece of equipment is worn: a value kept
        // on the wrong kind would never count.
        let when = |applies: bool, name: &str, limits: RangeInclusive<i32>| {
            if applies {
                clamped(field(name), limits, 0)
            } else {
                0
            }
        };
        let (is_worn, is_drunk) = (WORN.contains(&kind), kind == DRUNK);
        let level_xp = when(is_drunk, "levelXpReward", LEVEL_XP);
        let clan_points = when(is_drunk, "clanPointsReward", CLAN_POINTS);
        let raid_assaults = when(is_drunk, "raidAssaultBonus", RAID_ASSAULTS);
        // The black market sells cheaper: an item giving something in another
        // module stays out of it, unless the server says otherwise.
        let gives_elsewhere = level_xp > 0 || clan_points > 0 || raid_assaults > 0;
        let is_on = |name: &str| field(name).and_then(Value::as_bool);
        let emoji = Some(text(field("emoji"))).filter(|emoji| !emoji.is_empty());

        let mut row = ActiveModel {
            name: Set(name.to_string()),
            description: Set(description.to_string()),
            emoji: Set(emoji.unwrap_or(USUAL_EMOJI).to_string()),
            kind: Set(kind.to_string()),
            atk_bonus: Set(when(is_worn, "atkBonus", STATISTIC)),
            def_bonus: Set(when(is_worn, "defBonus", STATISTIC)),
            spd_bonus: Set(when(is_worn, "spdBonus", STATISTIC)),
            hp_bonus: Set(when(is_worn, "hpBonus", STATISTIC)),
            hp_restore: Set(when(is_drunk, "hpRestore", STATISTIC)),
            energy_restore: Set(when(is_drunk, "energyRestore", STATISTIC)),
            level_xp_reward: Set(level_xp),
            clan_points_reward: Set(clan_points),
            raid_assault_bonus: Set(raid_assaults),
            price: Set(price.trunc() as i32),
            purchasable: Set(is_on("purchasable").unwrap_or(true)),
            black_market_eligible: Set(is_on("blackMarketEligible").unwrap_or(!gives_elsewhere)),
            ..Default::default()
        };
        // Left out, these stay as they are.
        if let Some(rarity) = rarity {
            row.rarity = Set(rarity.to_string());
        }
        if let Some(level) = field("levelRequired") {
            row.level_required = Set(clamped(Some(level), LEVEL, 0));
        }
        if let Some(enchantment) = enchantment {
            row.enchant_id = Set(Some(enchantment.to_string()));
            row.enchant_tier = Set(clamped(field("enchantTier"), 1..=HIGHEST_STEP, 1));
        }
        if let Some(is_salvageable) = is_on("salvageable") {
            row.salvageable = Set(is_salvageable);
        }
        Ok((row, price))
    }
}

/// Refuses `sent` when it isn't one of `known`; `why` shows both.
fn check_known(sent: &str, known: &[&str], why: &str) -> Result<(), Failure> {
    if known.contains(&sent) {
        return Ok(());
    }
    Err(wrong_saying(&tf(why, &[sent, known.join(", ").as_str()])))
}
