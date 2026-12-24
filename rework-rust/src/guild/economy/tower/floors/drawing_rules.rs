//! What a drawing may hold.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::Value;

/// The sides of a floor, from the smallest to the largest.
pub(crate) const SIDE: RangeInclusive<i32> = 3..=20;

pub(crate) const MOST_ROOMS: usize = 300;

/// The drawn floors at most, their variants included.
pub(crate) const MOST_FLOORS: u16 = 300;

pub(super) const LONGEST_NAME: usize = 40;

pub(super) const LONGEST_FOE: usize = 100;

pub(super) const MOST_TRAITS: usize = 2;

pub(super) const MOST_OFFERS: usize = 4;

pub(super) const WEIGHT: RangeInclusive<i32> = 1..=100;

pub(super) const USUAL_WEIGHT: i32 = 10;

pub(super) const ROOMS: [&str; 30] = [
    "START",
    "WELL",
    "ENTRANCE",
    "MONSTER",
    "ELITE",
    "AMBUSH",
    "WANDERER",
    "PRISONER",
    "BOSS",
    "STAIRS",
    "EXIT",
    "COLLAPSE",
    "TOLL",
    "TRIAL",
    "GATE",
    "SEAL",
    "CHEST",
    "MIMIC",
    "CAMPFIRE",
    "MERCHANT",
    "MERCENARY",
    "MENTOR",
    "ORACLE",
    "FOUNTAIN",
    "SHRINE",
    "EVENT",
    "TRAP",
    "WARP_A",
    "WARP_B",
    "EMPTY",
];

pub(super) const ENTRIES: [&str; 3] = ["START", "WELL", "ENTRANCE"];

pub(super) const WELLS: RangeInclusive<usize> = 2..=4;

pub(super) const ENTRANCES: RangeInclusive<usize> = 2..=3;

pub(super) const EXITS: [&str; 6] = ["BOSS", "STAIRS", "GATE", "EXIT", "COLLAPSE", "TOLL"];

/// The rooms whose creature may be chosen.
pub(super) const WITH_FOE: [&str; 6] = [
    "MONSTER", "ELITE", "BOSS", "COLLAPSE", "WANDERER", "PRISONER",
];

/// The rooms that may hold a key of the sealed stairs.
pub(super) const WITH_KEY: [&str; 3] = ["ELITE", "CHEST", "TRIAL"];

pub(super) const CHESTS: [&str; 3] = ["BOTH", "GOLD", "GEAR"];

pub(super) const TRAITS: [&str; 6] = [
    "ARMORED",
    "VAMPIRIC",
    "SWIFT",
    "THORNY",
    "BERSERK",
    "REGENERATING",
];

pub(super) const CAPTIVES: [&str; 4] = ["RANDOM", "GOLD", "POTION", "ALLY"];

pub(super) const MECHANICS: [&str; 5] = ["RANDOM", "NONE", "SHIELD", "SUMMONER", "PHASES"];

pub(super) const EVENTS: [&str; 6] = [
    "RANDOM",
    "BLOOD_ALTAR",
    "GAMBLER",
    "SPRING",
    "BLACKSMITH",
    "CURSED_PACT",
];

pub(super) const MODIFIERS: [&str; 7] = [
    "NONE", "FLOODED", "BURNING", "BLESSED", "MIST", "FROST", "MOONLESS",
];

pub(super) const THEMES: [&str; 8] = [
    "AUTO", "STONE", "MOSS", "CRYPT", "ICE", "FORGE", "ARCANE", "ABYSS",
];

/// The one of `choices` that was sent, the first when it is none of them.
pub(super) fn chosen(sent: Option<&Value>, choices: &[&'static str]) -> &'static str {
    known_choice(sent.and_then(Value::as_str).unwrap_or_default(), choices)
}

fn known_choice(sent: &str, choices: &[&'static str]) -> &'static str {
    let known = choices.iter().find(|choice| **choice == sent);
    known.or(choices.first()).copied().unwrap_or_default()
}
