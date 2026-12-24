//! The limits of the drops' settings: those of `packages/shared/src/drops/policy.ts`,
//! which the bot applies when it saves them.
use runique::prelude::*;

pub use guild_drops::formulaires::{
    ALL_SHARES as ITEM_WEIGHT_TOTAL, ITEM_KIND as ITEM, MOST_ITEMS as ITEM_POOL_MOST,
};

#[derive(Clone, Copy, Serialize)]
pub struct Range {
    pub min: i64,
    pub max: i64,
}

const fn allowed_range(min: i64, max: i64) -> Range {
    Range { min, max }
}

pub const INTERVAL_MINUTES: Range = allowed_range(5, 10_080);
pub const AMOUNT: Range = allowed_range(1, 1_000_000);
pub const ITEM_QUANTITY: Range = allowed_range(1, 10);
pub const RACE_WINNERS: Range = allowed_range(2, 50);
pub const WINDOW_MINUTES: Range = allowed_range(5, 1_440);
pub const LIFETIME_MINUTES: Range = allowed_range(5, 1_440);
pub const ACTIVITY_MESSAGES: Range = allowed_range(1, 50);
pub const ACTIVITY_WINDOW_MINUTES: Range = allowed_range(5, 120);
pub const ITEM_WEIGHT: Range = allowed_range(1, 100);
pub const CLAIM_DAILY_MOST: i64 = 100;
pub const CLAIM_MEMBER_DAYS_MOST: i64 = 365;
/// The catalogue is searched from that many items.
pub const ITEM_SEARCH_FROM: usize = 8;

pub const JACKPOT_CHANCES: [i64; 3] = [10, 20, 50];
pub const JACKPOT_MULTIPLIERS: [i64; 3] = [3, 5, 10];
/// The notches of the simple settings: one drop in `.0`, worth `.1` times more.
pub const JACKPOT_STEPS: [(i64, i64); 3] = [(10, 3), (20, 5), (50, 10)];
/// The same for the wait: `.0` messages of members in `.1` minutes.
pub const ACTIVITY_STEPS: [(i64, i64); 5] = [(2, 15), (3, 15), (5, 15), (10, 20), (20, 30)];
/// The notch a wait just turned on starts at, counted from one.
pub const ACTIVITY_USUAL_STEP: usize = 3;
/// No message is waited for.
pub const ACTIVITY_OFF: i64 = 0;

/// The usual durations under each field of minutes.
pub const INTERVAL_PRESETS: [i64; 8] = [30, 60, 180, 360, 720, 1_440, 4_320, 10_080];
pub const LIFETIME_PRESETS: [i64; 7] = [5, 10, 15, 30, 60, 120, 360];
pub const WINDOW_PRESETS: [i64; 5] = [5, 10, 15, 30, 60];
pub const ACTIVITY_PRESETS: [i64; 5] = [5, 15, 30, 60, 120];

/// When the message of a closed drop is removed, in minutes; zero is never.
pub const DELETE_AFTER: [i64; 6] = [0, 5, 30, 60, 360, 1_440];

/// The order the catalogue is shown in; a rarity it doesn't know goes first.
pub const RARITIES: [(&str, &str); 5] = [
    ("COMMON", "eco_rarity_common"),
    ("UNCOMMON", "eco_rarity_uncommon"),
    ("RARE", "eco_rarity_rare"),
    ("EPIC", "eco_rarity_epic"),
    ("LEGENDARY", "eco_rarity_legendary"),
];

/// `presets` kept between the ends of `range`, as `forms/duration_presets.html`
/// takes them.
pub fn presets_within(presets: &[i64], range: Range) -> String {
    let kept: Vec<_> = presets
        .iter()
        .filter(|preset| (range.min..=range.max).contains(preset))
        .map(i64::to_string)
        .collect();
    kept.join(" ")
}

/// The module whose resource a kind of drop gives.
pub fn module_of(kind: &str) -> &'static str {
    match kind {
        "XP" => "leveling",
        "CLAN_POINTS" => "clans",
        _ => "economy",
    }
}

/// Points for all kinds but the items, counted in copies.
pub fn amounts_of(kind: &str) -> Range {
    if kind == ITEM { ITEM_QUANTITY } else { AMOUNT }
}

/// What a kind gives until the server sets it.
pub fn usual_amounts(kind: &str) -> Range {
    match kind {
        "XP" => allowed_range(50, 250),
        "RPG_XP" => allowed_range(25, 150),
        "CLAN_POINTS" => allowed_range(10, 60),
        "COINS" => allowed_range(50, 300),
        _ => allowed_range(1, 1),
    }
}

/// A part of the usual amounts, rounded as JavaScript rounds and never under
/// the least amount.
pub fn part_of(amount: i64, parts: i64) -> i64 {
    ((amount * 2 + parts) / (parts * 2)).max(AMOUNT.min)
}

pub const USUAL_INTERVAL: i64 = 360;
pub const USUAL_RACE_WINNERS: i64 = 3;
pub const USUAL_WINDOW: i64 = 10;
pub const USUAL_ACTIVITY_WINDOW: i64 = 15;
