//! What is worn in the Tower, and lost with the climb.
use serde::{Deserialize, Serialize};

use crate::{
    chance::{
        SeededRng,
        js_numbers::{as_js, rounded},
    },
    tower::choices::{FoeRank, Perk, Rarity},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slot {
    Weapon,
    Armor,
    Relic,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gear {
    pub slot: Slot,
    pub name: String,
    pub emoji: String,
    pub rarity: Rarity,
    #[serde(serialize_with = "as_js")]
    pub attack: f64,
    #[serde(serialize_with = "as_js")]
    pub defense: f64,
    #[serde(serialize_with = "as_js")]
    pub speed: f64,
    #[serde(serialize_with = "as_js")]
    pub max_health: f64,
    #[serde(rename = "critChance", serialize_with = "as_js")]
    pub critical_chance: f64,
    #[serde(serialize_with = "as_js")]
    pub lifesteal: f64,
    #[serde(serialize_with = "as_js")]
    pub thorns: f64,
    #[serde(serialize_with = "as_js")]
    pub armor_piercing: f64,
    /// Only a relic has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perk: Option<Perk>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GearSet {
    pub weapon: Option<Gear>,
    pub armor: Option<Gear>,
    pub relic: Option<Gear>,
}

impl GearSet {
    pub fn worn(&self) -> impl Iterator<Item = &Gear> {
        [&self.weapon, &self.armor, &self.relic]
            .into_iter()
            .flatten()
    }

    pub const fn piece_mut(&mut self, slot: Slot) -> &mut Option<Gear> {
        match slot {
            Slot::Weapon => &mut self.weapon,
            Slot::Armor => &mut self.armor,
            Slot::Relic => &mut self.relic,
        }
    }
}

/// Where a piece comes from: it decides how rare it may be.
#[derive(Clone, Copy, Debug)]
pub enum LootSource {
    Foe(FoeRank),
    Treasure,
    Merchant,
}

impl LootSource {
    /// The weights of the rarities, from the most common.
    const fn weights(self) -> [f64; 5] {
        match self {
            Self::Foe(FoeRank::Combat) => [83.62, 12.0, 3.5, 0.8, 0.08],
            Self::Foe(FoeRank::Elite) => [74.3, 16.0, 7.5, 2.0, 0.2],
            Self::Foe(FoeRank::Boss) => [48.7, 30.0, 15.0, 5.5, 0.8],
            Self::Treasure => [78.3, 14.0, 6.0, 1.5, 0.2],
            Self::Merchant => [70.8, 18.0, 9.0, 2.0, 0.2],
        }
    }
}

impl Rarity {
    const fn strength(self) -> f64 {
        match self {
            Self::Common => 1.0,
            Self::Uncommon => 1.2,
            Self::Rare => 1.45,
            Self::Epic => 1.75,
            Self::Legendary => 2.1,
        }
    }

    /// The chance that a relic does something no other can.
    const fn perk_chance(self) -> f64 {
        match self {
            Self::Common | Self::Uncommon => 0.0,
            Self::Rare => 0.05,
            Self::Epic => 0.15,
            Self::Legendary => 0.3,
        }
    }
}

const WEAPONS: [&str; 5] = [
    "Lame d'escalier",
    "Hache du palier",
    "Arc des meurtrières",
    "Bâton de vigie",
    "Marteau de rampe",
];
const ARMORS: [&str; 4] = [
    "Cotte de gardien",
    "Plastron de pierre",
    "Manteau des courants d'air",
    "Brigandine rouillée",
];
const RELICS: [&str; 5] = [
    "Œil de la Tour",
    "Clé sans serrure",
    "Sablier fêlé",
    "Plume d'aigle",
    "Dent de dragon",
];

/// What a plain piece gives at a height, before its rarity: attack, speed of a
/// weapon, defense, health, speed of a relic.
struct PlainGear {
    attack: f64,
    weapon_speed: f64,
    defense: f64,
    health: f64,
    relic_speed: f64,
}

impl PlainGear {
    fn at(level: i32) -> Self {
        let level = f64::from(level);
        Self {
            attack: 6.0 + level * 2.2,
            weapon_speed: 1.0 + level * 0.4,
            defense: 4.0 + level * 1.6,
            health: 12.0 + level * 5.0,
            relic_speed: 2.0 + level * 0.6,
        }
    }
}

/// A piece drawn at this height.
pub fn drawn_gear(level: i32, source: LootSource, luck: &mut SeededRng) -> Gear {
    let slot = luck.one_of([Slot::Weapon, Slot::Armor, Slot::Relic]);
    let mut weights = [(Rarity::Common, 0.0); 5];
    for (place, both) in weights
        .iter_mut()
        .zip(Rarity::ALL.into_iter().zip(source.weights()))
    {
        *place = both;
    }
    let rarity = luck.weighted(&weights).unwrap_or(Rarity::Common);
    let strength = rarity.strength();
    let name = match slot {
        Slot::Weapon => luck.one_of(WEAPONS),
        Slot::Armor => luck.one_of(ARMORS),
        Slot::Relic => luck.one_of(RELICS),
    };
    let mut gear = Gear {
        slot,
        name: name.to_string(),
        emoji: String::new(),
        rarity,
        attack: 0.0,
        defense: 0.0,
        speed: 0.0,
        max_health: 0.0,
        critical_chance: 0.0,
        lifesteal: 0.0,
        thorns: 0.0,
        armor_piercing: 0.0,
        perk: None,
    };
    let plain = PlainGear::at(level);
    let spread =
        |plain: f64, luck: &mut SeededRng| rounded(plain * (strength * (0.85 + luck.draw() * 0.3)));
    match slot {
        Slot::Weapon => {
            gear.attack = spread(plain.attack, luck);
            if luck.happens(0.3) {
                gear.speed = spread(plain.weapon_speed, luck);
            }
        }
        Slot::Armor => {
            gear.defense = spread(plain.defense, luck);
            gear.max_health = spread(plain.health, luck);
        }
        Slot::Relic => {
            gear.speed = spread(plain.relic_speed, luck);
            let power = |plain: f64| rounded(plain * strength * 100.0) / 100.0;
            match luck.below(4) {
                0 => gear.critical_chance = power(0.04),
                1 => gear.lifesteal = power(0.05),
                2 => gear.thorns = power(0.1),
                _ => gear.armor_piercing = power(0.1),
            }
            if luck.happens(rarity.perk_chance()) {
                gear.perk = Some(luck.one_of(Perk::ALL));
            }
        }
    }
    gear
}

/// The piece of someone who fell, brought to the height it is found at: a
/// weapon left very high would crush the first floors.
pub fn rescaled(gear: &Gear, level: i32) -> Gear {
    let strength = gear.rarity.strength();
    let plain = PlainGear::at(level);
    let mut scaled = gear.clone();
    match gear.slot {
        Slot::Weapon => {
            scaled.attack = rounded(plain.attack * strength);
            scaled.speed = if gear.speed > 0.0 {
                rounded(plain.weapon_speed * strength)
            } else {
                0.0
            };
        }
        Slot::Armor => {
            scaled.defense = rounded(plain.defense * strength);
            scaled.max_health = rounded(plain.health * strength);
        }
        // Its power only follows its rarity.
        Slot::Relic => scaled.speed = rounded(plain.relic_speed * strength),
    }
    scaled
}
