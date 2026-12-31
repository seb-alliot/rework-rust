//! What every fight of the game asks of who fights: the boss, the dungeon, the arena, the
//! raid and the fight played turn by turn (`rpgDuel.ts`, `rpgCombatMath.ts`).
use super::{
    attack::{Blow, Hit},
    classes::Skill,
};
use crate::{chance::SeededRng, characters::statistics::Statistics};

/// The chance of a critical blow a monster has.
pub const MONSTER_CRITICAL: f64 = 0.08;

pub trait Fights {
    /// Its numbers, with everything it wears.
    fn statistics(&self) -> Statistics;

    /// The skills it may use, none for a monster.
    fn skills(&self) -> &[Skill] {
        &[]
    }

    /// The skill that strikes the hardest, the first of them when several do.
    fn best_skill(&self) -> Option<&Skill> {
        let skills = self.skills().iter();
        let striking = skills.filter(|skill| skill.effect.damage_multiplier > 0.0);
        striking.reduce(|best, skill| {
            if skill.effect.damage_multiplier > best.effect.damage_multiplier {
                skill
            } else {
                best
            }
        })
    }

    /// Strikes `target`, with `skill` or plainly. `guard` multiplies its defense: 1, or 2
    /// for someone on guard.
    fn blow(
        &self,
        skill: Option<&Skill>,
        target: &Statistics,
        guard: f64,
        luck: &mut SeededRng,
    ) -> Hit {
        let own = self.statistics();
        let effect = skill.map(|skill| &skill.effect);
        let piercing = effect.and_then(|effect| effect.armor_piercing);
        let lifesteal = effect.and_then(|effect| effect.lifesteal);
        Blow {
            attack: own.attack,
            target_defense: target.defense,
            speed: own.speed,
            critical_chance: own.critical_chance,
            armor_piercing: own.armor_piercing.max(piercing.unwrap_or(0.0)),
            skill: effect.map_or(1.0, |effect| effect.damage_multiplier),
            guard,
            damage_reduction: target.damage_reduction,
            // The life a skill steals adds to that of the enchantments.
            lifesteal: own.lifesteal + lifesteal.unwrap_or(0.0),
            thorns: target.thorns,
        }
        .strike(luck)
    }
}

/// The numbers of a monster: neither shares nor thorns.
pub fn of_monster(attack: i32, defense: i32, speed: i32, health: i32) -> Statistics {
    Statistics {
        attack: f64::from(attack),
        defense: f64::from(defense),
        speed: f64::from(speed),
        max_health: f64::from(health),
        critical_chance: MONSTER_CRITICAL,
        armor_piercing: 0.0,
        damage_reduction: 0.0,
        lifesteal: 0.0,
        thorns: 0.0,
    }
}
