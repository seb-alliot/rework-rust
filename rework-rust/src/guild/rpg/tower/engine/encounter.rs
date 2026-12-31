//! Who the player fights. What an older climb lacks takes its plain value.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::notices::LogEntry;
use crate::{
    chance::js_numbers::{as_js, some_as_js},
    tower::choices::{CaptiveKind, FoeRank, Mechanic, Trait},
};

/// The lines of a fight that are kept.
const LINES_KEPT: usize = 6;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Encounter {
    #[serde(rename = "kind")]
    pub rank: FoeRank,
    pub name: String,
    pub emoji: String,
    #[serde(serialize_with = "as_js")]
    pub health: f64,
    #[serde(serialize_with = "as_js")]
    pub max_health: f64,
    #[serde(serialize_with = "as_js")]
    pub attack: f64,
    #[serde(serialize_with = "as_js")]
    pub defense: f64,
    #[serde(serialize_with = "as_js")]
    pub speed: f64,
    /// The turns before each skill is ready again.
    pub cooldowns: BTreeMap<String, i32>,
    /// The guard of the player, for one blow.
    #[serde(serialize_with = "as_js")]
    pub defense_multiplier: f64,
    /// The player avoids the next blow.
    pub evade: bool,
    pub log: Vec<LogEntry>,
    /// The blows it struck.
    #[serde(default)]
    pub turn: i32,
    /// Its next blow is a heavy one.
    #[serde(rename = "charging", default)]
    pub is_charging: bool,
    #[serde(rename = "enraged", default)]
    pub is_enraged: bool,
    /// The player was on guard: their next blow is stronger.
    #[serde(default)]
    pub riposte: bool,
    #[serde(default)]
    pub traits: Vec<Trait>,
    #[serde(default)]
    pub mechanic: Option<Mechanic>,
    /// Takes the blows before the health.
    #[serde(default, serialize_with = "as_js")]
    pub shield: f64,
    #[serde(default)]
    pub minions: i32,
    /// The second phase has started.
    #[serde(rename = "phased", default)]
    pub is_phased: bool,
    /// The player has already struck.
    #[serde(rename = "opened", default)]
    pub is_opened: bool,
    #[serde(default)]
    pub last_stand_used: bool,
    #[serde(rename = "mimic", default)]
    pub is_mimic: bool,
    /// Beating it opens the exit.
    #[serde(default)]
    pub opens_exit: bool,
    /// The lair of a wandering monster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanderer: Option<String>,
    /// Caught in an ambush, the player can't flee.
    #[serde(rename = "ambush", default)]
    pub is_ambush: bool,
    /// Beating a jailer frees the prisoner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captive: Option<CaptiveKind>,
    /// The strength set on the room, when it isn't the usual one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "some_as_js"
    )]
    pub power: Option<f64>,
    /// What the gold and the chance of loot are multiplied by.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "some_as_js"
    )]
    pub bounty: Option<f64>,
}

impl Encounter {
    pub fn has(&self, wanted: Trait) -> bool {
        self.traits.contains(&wanted)
    }

    /// The shield takes the damage first.
    pub(super) fn hurt(&mut self, damage: f64, log: &mut Vec<LogEntry>) {
        let mut rest = damage;
        if self.shield > 0.0 && rest > 0.0 {
            let absorbed = self.shield.min(rest);
            self.shield -= absorbed;
            rest -= absorbed;
            log.push(LogEntry::Shield { damage: absorbed });
            if self.shield <= 0.0 {
                log.push(LogEntry::ShieldBroken);
            }
        }
        self.health = (self.health - rest).max(0.0);
    }

    /// Takes back some health, and gives how much.
    pub(super) fn recover(&mut self, health: f64) -> f64 {
        let recovered = health.min(self.max_health - self.health);
        self.health += recovered;
        recovered
    }

    /// Keeps the last lines only.
    pub(super) fn keep(&mut self, log: Vec<LogEntry>) {
        self.log.extend(log);
        let old = self.log.len().saturating_sub(LINES_KEPT);
        self.log.drain(..old);
    }

    pub fn is_ready(&self, skill_id: &str) -> bool {
        self.cooldowns.get(skill_id).is_none_or(|turns| *turns <= 0)
    }

    pub(super) fn is_under(&self, share: f64) -> bool {
        self.health > 0.0 && self.health <= self.max_health * share
    }
}
