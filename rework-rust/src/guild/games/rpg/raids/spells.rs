//! The spells of a boss, and which one it casts.
use std::collections::HashMap;

use serde::Deserialize;

/// A spell as it is copied on a raid, once checked: `guild_economy` reads the
/// ones written on a boss.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spell {
    pub id: String,
    pub name: String,
    pub emoji: String,
    /// The turns before it can be cast again in the same assault.
    pub cooldown_turns: i32,
    /// Only cast once the health of the team is under this share.
    #[serde(default)]
    pub trigger_below_health: Option<f64>,
    pub effect: SpellEffect,
}

/// The shares go from 0 to 1.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SpellEffect {
    /// 0 for a spell that doesn't strike.
    pub damage_multiplier: f64,
    pub armor_piercing: f64,
    /// Given back to the boss, on the health of the whole team.
    pub lifesteal: f64,
    pub damage_reduction: f64,
    pub thorns: f64,
    pub defense_multiplier: f64,
    /// The player loses their next turn.
    pub stun_next_turn: bool,
    /// How many exchanges what protects the boss lasts.
    pub duration_turns: i32,
}

impl Default for SpellEffect {
    fn default() -> Self {
        Self {
            damage_multiplier: 0.0,
            armor_piercing: 0.0,
            lifesteal: 0.0,
            damage_reduction: 0.0,
            thorns: 0.0,
            defense_multiplier: 1.0,
            stun_next_turn: false,
            duration_turns: 1,
        }
    }
}

/// The spell cast at this turn, `None` for a plain blow. Those of a cornered
/// boss come first, the lowest threshold before the others: an ordinary strike
/// must not take the end of the raid away.
pub(super) fn chosen<'a>(
    spells: &'a [Spell],
    health_share: f64,
    cooldowns: &HashMap<&str, i32>,
) -> Option<&'a Spell> {
    let ready = || {
        spells.iter().filter(|spell| {
            let turns = cooldowns.get(spell.id.as_str());
            let threshold = spell.trigger_below_health;
            turns.is_none_or(|turns| *turns <= 0)
                && threshold.is_none_or(|threshold| health_share <= threshold)
        })
    };
    let cornered = ready().filter_map(|spell| Some((spell.trigger_below_health?, spell)));
    let cornered = cornered.min_by(|(one, _), (other, _)| one.total_cmp(other));
    cornered.map(|(_, spell)| spell).or_else(|| ready().next())
}
