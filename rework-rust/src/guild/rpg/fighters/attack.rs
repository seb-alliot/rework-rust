//! The blow shared by every fight of the game (`rpgCombatMath.ts`).
use crate::chance::{SeededRng, js_numbers::within};

pub const CRITICAL: f64 = 1.6;

/// The defense at which half of a blow gets through.
const DEFENSE_SCALE: f64 = 90.0;

/// What always gets through: nobody is out of reach.
const LEAST_THROUGH: f64 = 0.25;

/// A blow, and who receives it. The shares go from 0 to 1.
pub struct Blow {
    pub attack: f64,
    pub target_defense: f64,
    /// The speed of who strikes widens the damage.
    pub speed: f64,
    pub critical_chance: f64,
    /// The share of the defense that is ignored.
    pub armor_piercing: f64,
    /// 1 for a plain blow.
    pub skill: f64,
    /// 2 for someone on guard.
    pub guard: f64,
    pub damage_reduction: f64,
    /// The share of the damage given back to who strikes.
    pub lifesteal: f64,
    /// The share of the damage sent back to who strikes.
    pub thorns: f64,
}

impl Default for Blow {
    fn default() -> Self {
        Self {
            attack: 0.0,
            target_defense: 0.0,
            speed: 0.0,
            critical_chance: 0.0,
            armor_piercing: 0.0,
            skill: 1.0,
            guard: 1.0,
            damage_reduction: 0.0,
            lifesteal: 0.0,
            thorns: 0.0,
        }
    }
}

pub struct Hit {
    pub damage: f64,
    pub is_critical: bool,
    pub healed: f64,
    pub reflected: f64,
}

/// The share of a blow that gets through `defense`.
pub fn through(defense: f64) -> f64 {
    LEAST_THROUGH.max(DEFENSE_SCALE / (DEFENSE_SCALE + defense.max(0.0)))
}

impl Blow {
    /// Strikes: two draws, the spread of the damage then the critical one.
    pub fn strike(&self, luck: &mut SeededRng) -> Hit {
        let pierced = self.target_defense * (1.0 - within(self.armor_piercing, 0.0, 1.0));
        let defense = pierced * self.guard;

        let spread = (luck.draw() * (self.speed / 3.0).floor().max(1.0)).floor();
        let plain = (self.attack * through(defense)).floor().max(1.0) + spread;

        let with_skill = plain * self.skill;
        let is_critical = luck.happens(self.critical_chance);
        let struck = if is_critical {
            with_skill * CRITICAL
        } else {
            with_skill
        };
        let reduced = struck * (1.0 - within(self.damage_reduction, 0.0, 0.9));
        let damage = reduced.floor().max(1.0);
        Hit {
            damage,
            is_critical,
            healed: (damage * within(self.lifesteal, 0.0, 1.0)).floor(),
            reflected: (damage * within(self.thorns, 0.0, 1.0)).floor(),
        }
    }
}
