//! An assault of a raid (`rpgRaidCombat.ts`). The health to bring down is that
//! of the team, the boss casts spells, and the fight stops after some turns
//! even when nobody fell.
use super::{
    boss_effects::BossEffects,
    spells::{Spell, chosen},
};
use crate::{
    chance::SeededRng,
    fighters::{attack::Blow, classes::Skill},
};

/// Beyond, neither the player nor the boss moves enough any more.
pub const MOST_TURNS: usize = 30;

const BOSS_CRITICAL: f64 = 0.08;

/// Who strikes, with everything they wear. The shares go from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Fighter {
    pub attack: f64,
    pub defense: f64,
    pub speed: f64,
    pub max_health: f64,
    pub critical_chance: f64,
    pub armor_piercing: f64,
    pub damage_reduction: f64,
    pub lifesteal: f64,
    pub thorns: f64,
}

pub struct Boss<'a> {
    pub attack: f64,
    pub defense: f64,
    pub speed: f64,
    pub spells: &'a [Spell],
}

pub struct Assault<'a> {
    pub fighter: Fighter,
    pub health: f64,
    pub skills: &'a [Skill],
    pub boss: Boss<'a>,
    /// What the team still has to bring down, and what it had at first.
    pub remaining: f64,
    pub total: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Player,
    Boss,
}

#[derive(Clone, Debug)]
pub struct Turn<'a> {
    pub side: Side,
    pub damage: f64,
    pub is_critical: bool,
    /// The spell the boss cast.
    pub spell: Option<&'a Spell>,
    pub player_health: f64,
    pub remaining: f64,
}

#[derive(Debug)]
pub struct AssaultEnd<'a> {
    pub turns: Vec<Turn<'a>>,
    /// What was really taken from the boss, its heals deducted.
    pub damage_dealt: f64,
    pub damage_taken: f64,
    pub is_killing_blow: bool,
    pub has_survived: bool,
    pub remaining: f64,
}

struct Fight<'a> {
    assault: &'a Assault<'a>,
    best_skill: Option<&'a Skill>,
    skill_wait: i32,
    health: f64,
    remaining: f64,
    total: f64,
    effects: BossEffects<'a>,
    damage_dealt: f64,
    damage_taken: f64,
    turns: Vec<Turn<'a>>,
}

impl Assault<'_> {
    pub fn run(&self, luck: &mut SeededRng) -> AssaultEnd<'_> {
        let mut fight = Fight {
            assault: self,
            best_skill: self.best_skill(),
            skill_wait: 0,
            health: self.health.max(1.0),
            remaining: self.remaining.max(0.0),
            total: self.total.max(1.0),
            effects: BossEffects::none(),
            damage_dealt: 0.0,
            damage_taken: 0.0,
            turns: Vec::new(),
        };
        let mut is_player_turn = self.fighter.speed >= self.boss.speed;
        for _ in 0..MOST_TURNS {
            if fight.health <= 0.0 || fight.remaining <= 0.0 {
                break;
            }
            if is_player_turn {
                fight.player_turn(luck);
            } else {
                fight.boss_turn(luck);
                fight.effects.shorten_waits();
            }
            fight.effects.age();
            is_player_turn = !is_player_turn;
        }
        AssaultEnd {
            damage_dealt: fight.damage_dealt.max(0.0),
            damage_taken: fight.damage_taken,
            is_killing_blow: fight.remaining <= 0.0,
            has_survived: fight.health > 0.0,
            remaining: fight.remaining,
            turns: fight.turns,
        }
    }

    /// The skill that strikes the hardest, the first of them when several do.
    fn best_skill(&self) -> Option<&Skill> {
        let striking = self.skills.iter();
        let striking = striking.filter(|skill| skill.effect.damage_multiplier > 0.0);
        striking.reduce(|best, skill| {
            if skill.effect.damage_multiplier > best.effect.damage_multiplier {
                skill
            } else {
                best
            }
        })
    }
}

impl<'a> Fight<'a> {
    fn note(&mut self, side: Side, damage: f64, is_critical: bool, spell: Option<&'a Spell>) {
        self.turns.push(Turn {
            side,
            damage,
            is_critical,
            spell,
            player_health: self.health,
            remaining: self.remaining,
        });
    }

    fn player_turn(&mut self, luck: &mut SeededRng) {
        if self.effects.stuns_player {
            // Lost, but it counts: being stunned costs time.
            self.effects.stuns_player = false;
            self.note(Side::Player, 0.0, false, None);
            return;
        }
        let fighter = &self.assault.fighter;
        let skill = self.best_skill.filter(|_| self.skill_wait == 0);
        let effect = skill.map(|skill| &skill.effect);
        let piercing = effect.and_then(|effect| effect.armor_piercing);
        let lifesteal = effect.and_then(|effect| effect.lifesteal);
        let hit = Blow {
            attack: fighter.attack,
            target_defense: self.assault.boss.defense,
            speed: fighter.speed,
            critical_chance: fighter.critical_chance,
            armor_piercing: fighter.armor_piercing.max(piercing.unwrap_or(0.0)),
            skill: effect.map_or(1.0, |effect| effect.damage_multiplier),
            guard: self.effects.defense.value,
            damage_reduction: self.effects.reduction.value,
            lifesteal: fighter.lifesteal + lifesteal.unwrap_or(0.0),
            thorns: 0.0,
        }
        .strike(luck);
        self.remaining = (self.remaining - hit.damage).max(0.0);
        self.damage_dealt += hit.damage;
        self.skill_wait = match skill {
            Some(skill) => skill.cooldown_turns,
            None => Ord::max(0, self.skill_wait - 1),
        };
        if hit.healed > 0.0 {
            self.health = fighter.max_health.min(self.health + hit.healed);
        }
        // The thorns answer the blow just struck, not the next one.
        if self.effects.thorns.turns > 0 {
            let reflected = (hit.damage * self.effects.thorns.value).floor().max(1.0);
            self.health = (self.health - reflected).max(0.0);
            self.damage_taken += reflected;
        }
        self.note(Side::Player, hit.damage, hit.is_critical, None);
    }

    fn boss_turn(&mut self, luck: &mut SeededRng) {
        let boss = &self.assault.boss;
        let share = self.remaining / self.total;
        let spell = chosen(boss.spells, share, &self.effects.cooldowns);
        if let Some(spell) = spell {
            self.effects.cast(spell);
        }
        let effect = spell.map(|spell| spell.effect);
        if effect.is_some_and(|effect| effect.damage_multiplier <= 0.0) {
            self.note(Side::Boss, 0.0, false, spell);
            return;
        }
        let fighter = &self.assault.fighter;
        let hit = Blow {
            attack: boss.attack,
            target_defense: fighter.defense,
            speed: boss.speed,
            critical_chance: BOSS_CRITICAL,
            armor_piercing: effect.map_or(0.0, |effect| effect.armor_piercing),
            skill: effect.map_or(1.0, |effect| effect.damage_multiplier),
            damage_reduction: fighter.damage_reduction,
            thorns: fighter.thorns,
            ..Blow::default()
        }
        .strike(luck);
        self.health = (self.health - hit.damage).max(0.0);
        self.damage_taken += hit.damage;
        // What an armor sends back counts as a blow of the player.
        if hit.reflected > 0.0 {
            self.remaining = (self.remaining - hit.reflected).max(0.0);
            self.damage_dealt += hit.reflected;
        }
        let lifesteal = effect.map_or(0.0, |effect| effect.lifesteal);
        if lifesteal > 0.0 {
            let before = self.remaining;
            let healed = (hit.damage * lifesteal).floor();
            self.remaining = self.total.min(before + healed);
            self.damage_dealt -= self.remaining - before;
        }
        self.note(Side::Boss, hit.damage, hit.is_critical, spell);
    }
}
