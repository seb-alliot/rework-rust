//! What a boss put on itself, and on the player, by its spells.
use std::collections::HashMap;

use super::spells::Spell;

/// An effect and the turns it has left. Each has its own: a shell cast after
/// burning scales mustn't make both last longer.
#[derive(Clone, Copy)]
pub(super) struct TimedEffect {
    pub value: f64,
    pub turns: i32,
    neutral: f64,
}

impl TimedEffect {
    const fn none(neutral: f64) -> Self {
        Self {
            value: neutral,
            turns: 0,
            neutral,
        }
    }

    const fn start(&mut self, value: f64, turns: i32) {
        self.value = value;
        self.turns = turns;
    }

    const fn age(&mut self) {
        if self.turns <= 0 {
            return;
        }
        self.turns -= 1;
        if self.turns == 0 {
            self.value = self.neutral;
        }
    }
}

pub(super) struct BossEffects<'a> {
    pub cooldowns: HashMap<&'a str, i32>,
    pub defense: TimedEffect,
    pub reduction: TimedEffect,
    pub thorns: TimedEffect,
    pub stuns_player: bool,
}

impl<'a> BossEffects<'a> {
    pub fn none() -> Self {
        Self {
            cooldowns: HashMap::new(),
            defense: TimedEffect::none(1.0),
            reduction: TimedEffect::none(0.0),
            thorns: TimedEffect::none(0.0),
            stuns_player: false,
        }
    }

    /// Casts a spell. The boss and the player each have their turn: an
    /// exchange counts for two.
    pub fn cast(&mut self, spell: &'a Spell) {
        self.cooldowns.insert(&spell.id, spell.cooldown_turns + 1);
        let effect = &spell.effect;
        let turns = effect.duration_turns * 2;
        let is_shell = effect.defense_multiplier > 0.0
            && effect.defense_multiplier.to_bits() != 1.0_f64.to_bits();
        if is_shell {
            self.defense.start(effect.defense_multiplier, turns);
        }
        if effect.damage_reduction > 0.0 {
            self.reduction.start(effect.damage_reduction, turns);
        }
        if effect.thorns > 0.0 {
            self.thorns.start(effect.thorns, turns);
        }
        self.stuns_player |= effect.stun_next_turn;
    }

    /// One turn passes on what protects the boss.
    pub const fn age(&mut self) {
        self.defense.age();
        self.reduction.age();
        self.thorns.age();
    }

    pub fn shorten_waits(&mut self) {
        for turns in self.cooldowns.values_mut() {
            *turns = Ord::max(0, *turns - 1);
        }
    }
}
