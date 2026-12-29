//! The merchants of the Tower: what they sell, and for how much.
use serde::{Deserialize, Serialize};

use super::gear::{Gear, LootSource, drawn_gear};
use crate::{
    chance::{
        SeededRng,
        js_numbers::{as_js, rounded},
    },
    tower::choices::OfferKind,
};

/// What a server sets of them. Every potion heals the same.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MerchantRules {
    /// Without any map; a drawn room chooses its own.
    pub offers: Vec<OfferKind>,
    pub potion_price: i32,
    pub potion_price_per_floor: i32,
    pub heal_price: i32,
    pub heal_price_per_floor: i32,
    pub heal_percent: i32,
    pub gear_price: i32,
    pub gear_price_per_floor: i32,
    pub potion_heal_percent: i32,
}

impl Default for MerchantRules {
    fn default() -> Self {
        Self {
            offers: OfferKind::ALL.to_vec(),
            potion_price: 20,
            potion_price_per_floor: 2,
            heal_price: 25,
            heal_price_per_floor: 3,
            heal_percent: 40,
            gear_price: 40,
            gear_price_per_floor: 5,
            potion_heal_percent: 35,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Offer {
    pub kind: OfferKind,
    #[serde(serialize_with = "as_js")]
    pub price: f64,
    #[serde(rename = "sold")]
    pub is_sold: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gear: Option<Gear>,
}

impl MerchantRules {
    /// The stall of a merchant, at `price_percent` of the usual prices.
    pub fn stall(
        &self,
        level: i32,
        kinds: &[OfferKind],
        price_percent: f64,
        luck: &mut SeededRng,
    ) -> Vec<Offer> {
        let mut stall = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let (plain, per_floor) = match kind {
                OfferKind::Potion => (self.potion_price, self.potion_price_per_floor),
                OfferKind::Heal => (self.heal_price, self.heal_price_per_floor),
                OfferKind::Gear => (self.gear_price, self.gear_price_per_floor),
            };
            let price = f64::from(plain) + f64::from(level) * f64::from(per_floor);
            let is_gear = *kind == OfferKind::Gear;
            stall.push(Offer {
                kind: *kind,
                price: rounded(price * price_percent / 100.0).max(1.0),
                is_sold: false,
                gear: is_gear.then(|| drawn_gear(level, LootSource::Merchant, luck)),
            });
        }
        stall
    }

    /// The price of new gear on a stall: a quarter of a piece.
    pub fn renewal_price(&self, level: i32) -> f64 {
        let price =
            f64::from(self.gear_price) + f64::from(level) * f64::from(self.gear_price_per_floor);
        rounded(price / 4.0).max(1.0)
    }
}
