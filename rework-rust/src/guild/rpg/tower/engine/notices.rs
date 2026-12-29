//! What the last action did, shown at the top of the next screen, and what
//! happened in each turn of a fight.
use serde::{Deserialize, Serialize};

use crate::{
    chance::js_numbers::as_js,
    tower::choices::{EventId, OfferKind, RoomKind},
};

/// The floor just reached.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Climbed {
    pub floor: i32,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LockKind {
    Key,
    Seal,
}

/// How far the exit is from being opened.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct LockProgress {
    pub kind: LockKind,
    pub done: usize,
    pub needed: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GiftKind {
    Gold,
    Potion,
    Ally,
}

/// What a freed prisoner gave.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CaptiveGift {
    pub kind: GiftKind,
    #[serde(serialize_with = "as_js")]
    pub amount: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Victory {
    pub name: String,
    pub emoji: String,
    #[serde(serialize_with = "as_js")]
    pub gold: f64,
    #[serde(serialize_with = "as_js")]
    pub healed: f64,
    /// The floor reached, when the exit was held by who fell.
    pub climbed: Option<Climbed>,
    #[serde(default)]
    pub lock: Option<LockProgress>,
    /// Who had fallen in this room.
    #[serde(default)]
    pub ghost: Option<String>,
    #[serde(default)]
    pub captive: Option<CaptiveGift>,
}

/// How an event ended.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EventEnd {
    pub id: EventId,
    pub option: usize,
    /// Health, gold or price, as the event goes.
    #[serde(serialize_with = "as_js")]
    pub amount: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Notice {
    Victory(Victory),
    Treasure {
        #[serde(serialize_with = "as_js")]
        gold: f64,
        #[serde(default)]
        lock: Option<LockProgress>,
    },
    /// The next wave of a trial.
    Wave {
        wave: i32,
        waves: i32,
        #[serde(serialize_with = "as_js")]
        gold: f64,
    },
    /// An exit crossed without any fight.
    Exit {
        exit: RoomKind,
        climbed: Option<Climbed>,
        #[serde(rename = "conquered", default)]
        is_conquered: bool,
    },
    Trap {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
        #[serde(rename = "dodged")]
        is_dodged: bool,
    },
    Hired {
        #[serde(serialize_with = "as_js")]
        gold: f64,
    },
    Learned {
        name: String,
        emoji: String,
        #[serde(serialize_with = "as_js")]
        gold: f64,
    },
    Ambush {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
    },
    /// A wandering monster attacks, over what the room had just given.
    Wanderer {
        #[serde(default)]
        before: Option<Box<Self>>,
    },
    Oracle {
        #[serde(serialize_with = "as_js")]
        gold: f64,
        /// Lifted the fog, instead of showing the way.
        #[serde(rename = "revealed")]
        is_revealed: bool,
    },
    Collapsed,
    TollPaid {
        #[serde(serialize_with = "as_js")]
        gold: f64,
        climbed: Option<Climbed>,
    },
    FountainDrink {
        #[serde(serialize_with = "as_js")]
        hp: f64,
        #[serde(serialize_with = "as_js")]
        cost: f64,
    },
    FountainDonate {
        #[serde(serialize_with = "as_js")]
        gold: f64,
    },
    MentorEmpty,
    Campfire {
        #[serde(serialize_with = "as_js")]
        hp: f64,
    },
    Potion {
        #[serde(serialize_with = "as_js")]
        hp: f64,
    },
    Equipped {
        name: String,
        emoji: String,
    },
    Scrapped {
        #[serde(serialize_with = "as_js")]
        gold: f64,
    },
    Blessed {
        id: String,
        rank: i32,
    },
    Bought {
        kind: OfferKind,
    },
    Fled {
        #[serde(serialize_with = "as_js")]
        gold: f64,
    },
    Rerolled,
    Event(EventEnd),
}

/// A line of a fight.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "camelCase")]
pub enum LogEntry {
    Attack {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
        #[serde(rename = "crit")]
        is_critical: bool,
    },
    Skill {
        name: String,
        emoji: String,
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
        #[serde(rename = "crit")]
        is_critical: bool,
    },
    /// A skill that doesn't strike.
    Support {
        name: String,
        emoji: String,
    },
    Defend {
        #[serde(default, serialize_with = "as_js")]
        hp: f64,
    },
    Potion {
        #[serde(serialize_with = "as_js")]
        hp: f64,
    },
    Heal {
        #[serde(serialize_with = "as_js")]
        hp: f64,
    },
    Monster {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
        #[serde(rename = "crit")]
        is_critical: bool,
        /// Announced on the turn before.
        #[serde(rename = "heavy", default)]
        is_heavy: bool,
        /// Received on guard.
        #[serde(rename = "parried", default)]
        is_parried: bool,
    },
    Evaded,
    Dodged,
    Charge,
    Enrage,
    Thorns {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
    },
    FoeDodged,
    Shield {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
    },
    ShieldBroken,
    Summon {
        count: i32,
    },
    Dispel,
    Phase,
    Regen {
        #[serde(serialize_with = "as_js")]
        hp: f64,
    },
    Drain {
        #[serde(serialize_with = "as_js")]
        hp: f64,
    },
    Spikes {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
    },
    LastStand,
    /// The blow of the mercenary.
    Ally {
        #[serde(rename = "dmg", serialize_with = "as_js")]
        damage: f64,
    },
}
