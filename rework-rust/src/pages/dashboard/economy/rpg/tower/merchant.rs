//! What the merchants met in the tower sell, and how much it costs up there.
use runique::prelude::*;

use super::{
    Tower,
    navigation::{Links, reward_parts},
    rules::SHOWN_FLOORS,
    settings::{Merchant, Settings},
};
use crate::pages::dashboard::{
    economy::rpg::{Known, figures::Figure},
    shared::translated_texts::{text, text_with},
};

/// The value of `?part=`.
pub const MERCHANT: &str = "merchant";

/// The bot's own limits.
const PRICE: (i64, i64) = (1, 100_000);
const PER_FLOOR: (i64, i64) = (0, 10_000);
const HEALED: (i64, i64) = (5, 100);

#[derive(Serialize)]
pub struct MerchantForm {
    parts: Links,
    writes: String,
    kept: String,
    goods: [Good; 3],
    potion_heals: [Figure; 1],
    preview: Vec<Preview>,
}

#[derive(Serialize)]
struct Good {
    id: &'static str,
    icon: &'static str,
    name: String,
    hint: String,
    is_sold: bool,
    figures: Vec<Figure>,
}

/// The page's script works out the prices of a floor.
#[derive(Serialize)]
struct Preview {
    label: String,
    floor: i64,
}

impl MerchantForm {
    pub fn of(tower: &Tower, known: &Known) -> Self {
        let settings = &tower.settings;
        let merchant = &settings.merchant;
        Self {
            parts: reward_parts(MERCHANT, tower, known.address),
            writes: Settings::writes(known.api),
            kept: settings.with(|_| {}),
            goods: goods(merchant),
            potion_heals: [Figure::of(
                "merchant.potionHealPercent",
                "eco_tower_merchant_potion_heal",
                merchant.potion_heal_percent,
                HEALED,
            )
            .hinted("eco_tower_merchant_potion_heal_hint")],
            preview: SHOWN_FLOORS
                .into_iter()
                .map(|floor| Preview {
                    label: text_with(
                        "eco_tower_merchant_preview",
                        &[("floor", &floor.to_string())],
                    ),
                    floor,
                })
                .collect(),
        }
    }
}

fn goods(merchant: &Merchant) -> [Good; 3] {
    let price = |name, value| Figure::of(name, "eco_tower_merchant_base_price", value, PRICE);
    let per_floor =
        |name, value| Figure::of(name, "eco_tower_merchant_per_floor", value, PER_FLOOR);
    let good = |id: &'static str, icon, name: &str, figures| Good {
        id,
        icon,
        name: text(name),
        hint: text(&format!("{name}_tip")),
        is_sold: merchant.offers.iter().any(|offer| offer == id),
        figures,
    };
    [
        good(
            "POTION",
            "flask-conical",
            "eco_tower_merchant_potion",
            vec![
                price("merchant.potionPrice", merchant.potion_price),
                per_floor(
                    "merchant.potionPricePerFloor",
                    merchant.potion_price_per_floor,
                ),
            ],
        ),
        good(
            "HEAL",
            "heart",
            "eco_tower_merchant_heal",
            vec![
                price("merchant.healPrice", merchant.heal_price),
                per_floor("merchant.healPricePerFloor", merchant.heal_price_per_floor),
                Figure::of(
                    "merchant.healPercent",
                    "eco_tower_merchant_heal_percent",
                    merchant.heal_percent,
                    HEALED,
                ),
            ],
        ),
        good(
            "GEAR",
            "swords",
            "eco_tower_merchant_gear",
            vec![
                price("merchant.gearPrice", merchant.gear_price),
                per_floor("merchant.gearPricePerFloor", merchant.gear_price_per_floor),
            ],
        ),
    ]
}
