//! The blows of a fight, on each side.
use super::{encounter::Encounter, notices::LogEntry, play::Play};
use crate::{
    chance::js_numbers::rounded,
    fighters::attack::Blow,
    tower::{
        choices::{Mechanic, Mood, Perk, Trait},
        numbers::{
            foes::{FOE_CRITICAL, HEAVY_BLOW, PARRIED_BLOW, RAGE, dodge_chance},
            skills::TowerSkill,
            stats::CoreStats,
        },
    },
};

/// The share of its damage a vampire takes back.
const DRAIN: f64 = 0.3;
/// The share of the damage thorns send back.
const SPIKES: f64 = 0.15;
const REGENERATION: f64 = 0.05;

/// A minion every three blows, each adding to the strength of its master.
const SUMMON_EVERY: i32 = 3;
const MOST_MINIONS: i32 = 3;
const MINION: f64 = 0.25;
/// A skill at least this strong scatters the minions.
const SCATTERING: f64 = 2.0;

/// The next blow after a guard.
const RIPOSTE: f64 = 1.3;
/// A weakened target, for a relic made to finish it.
const EXECUTE_THRESHOLD: f64 = 0.3;
const EXECUTE: f64 = 1.5;
/// The first blow of each side on a frozen floor.
const FROZEN_BLOW: f64 = 0.5;

const fn times(applies: bool, factor: f64) -> f64 {
    if applies { factor } else { 1.0 }
}

impl Play<'_> {
    /// Hurts the player. A relic may leave them standing, once a fight.
    fn hurt_player(&mut self, foe: &mut Encounter, damage: f64, log: &mut Vec<LogEntry>) {
        let left = self.state.hp - damage;
        if left <= 0.0 && self.has_perk(Perk::LastStand) && !foe.last_stand_used {
            foe.last_stand_used = true;
            self.state.hp = 1.0;
            log.push(LogEntry::LastStand);
            return;
        }
        self.state.hp = left.max(0.0);
    }

    /// The blow of the monster. The strongest ones announce a heavy blow one
    /// turn ahead: being on guard then parries it.
    pub fn foe_strikes(&mut self, foe: &mut Encounter, own: &CoreStats, log: &mut Vec<LogEntry>) {
        let is_heavy = std::mem::take(&mut foe.is_charging);
        if std::mem::take(&mut foe.evade) {
            log.push(LogEntry::Evaded);
        } else if self.luck.happens(dodge_chance(own.speed, foe.speed)) {
            log.push(LogEntry::Dodged);
        } else {
            self.foe_hits(foe, own, is_heavy, log);
        }
        foe.turn += 1;
        if foe.health <= 0.0 {
            return;
        }
        if foe.turn.checked_rem(foe.rank.blows_between_heavy()) == Some(0) {
            foe.is_charging = true;
            log.push(LogEntry::Charge);
        }
        let summons = foe.mechanic == Some(Mechanic::Summoner);
        if summons && foe.turn % SUMMON_EVERY == 0 && foe.minions < MOST_MINIONS {
            foe.minions += 1;
            log.push(LogEntry::Summon { count: foe.minions });
        }
        if foe.has(Trait::Regenerating) && foe.health < foe.max_health {
            let hp = foe.recover(rounded(foe.max_health * REGENERATION).max(1.0));
            log.push(LogEntry::Regen { hp });
        }
    }

    fn foe_hits(
        &mut self,
        foe: &mut Encounter,
        own: &CoreStats,
        is_heavy: bool,
        log: &mut Vec<LogEntry>,
    ) {
        let is_guarded = foe.defense_multiplier > 1.0;
        let power = match (is_heavy, is_guarded) {
            (false, _) => 1.0,
            (true, true) => PARRIED_BLOW,
            (true, false) => HEAVY_BLOW,
        };
        let is_frozen = self.mood() == Mood::Frost && foe.turn == 0;
        let blow = Blow {
            attack: foe.attack,
            target_defense: own.defense,
            speed: foe.speed,
            critical_chance: FOE_CRITICAL,
            skill: power
                * times(foe.is_enraged, RAGE)
                * (1.0 + MINION * f64::from(foe.minions))
                * times(is_frozen, FROZEN_BLOW),
            guard: foe.defense_multiplier,
            damage_reduction: own.damage_reduction,
            thorns: own.thorns,
            ..Blow::default()
        };
        let hit = blow.strike(&mut self.luck);
        log.push(LogEntry::Monster {
            damage: hit.damage,
            is_critical: hit.is_critical,
            is_heavy,
            is_parried: is_heavy && is_guarded,
        });
        self.hurt_player(foe, hit.damage, log);
        if foe.has(Trait::Vampiric) {
            let hp = foe.recover((hit.damage * DRAIN).floor());
            if hp > 0.0 {
                log.push(LogEntry::Drain { hp });
            }
        }
        if hit.reflected > 0.0 {
            log.push(LogEntry::Thorns {
                damage: hit.reflected,
            });
            foe.hurt(hit.reflected, log);
        }
    }

    /// The blow of the player, plain or with a skill.
    pub fn player_strikes(
        &mut self,
        foe: &mut Encounter,
        own: &CoreStats,
        skill: Option<&TowerSkill>,
        log: &mut Vec<LogEntry>,
    ) {
        // A swift monster dodges as the player does: the riposte is lost.
        if foe.has(Trait::Swift) && self.luck.happens(dodge_chance(foe.speed, own.speed)) {
            foe.riposte = false;
            foe.is_opened = true;
            log.push(LogEntry::FoeDodged);
            return;
        }
        let is_sure = self.has_perk(Perk::FirstStrike) && !foe.is_opened;
        let is_weak = foe.health <= foe.max_health * EXECUTE_THRESHOLD;
        let finishes = is_weak && self.has_perk(Perk::Execute);
        let is_frozen = self.mood() == Mood::Frost && !foe.is_opened;
        let effect = skill.map(|skill| &skill.effect);
        let strength = effect.map_or(1.0, |effect| effect.damage_multiplier);
        let piercing = effect.and_then(|effect| effect.armor_piercing);
        let lifesteal = effect.and_then(|effect| effect.lifesteal);
        let blow = Blow {
            attack: own.attack,
            target_defense: foe.defense,
            speed: own.speed,
            critical_chance: if is_sure { 1.0 } else { own.critical_chance },
            armor_piercing: own.armor_piercing.max(piercing.unwrap_or(0.0)),
            skill: strength
                * times(foe.riposte, RIPOSTE)
                * times(finishes, EXECUTE)
                * times(is_frozen, FROZEN_BLOW),
            lifesteal: own.lifesteal + lifesteal.unwrap_or(0.0),
            ..Blow::default()
        };
        let hit = blow.strike(&mut self.luck);
        foe.riposte = false;
        foe.is_opened = true;
        let (damage, is_critical) = (hit.damage, hit.is_critical);
        log.push(match skill {
            Some(skill) => LogEntry::Skill {
                name: skill.name.clone(),
                emoji: skill.emoji.clone(),
                damage,
                is_critical,
            },
            None => LogEntry::Attack {
                damage,
                is_critical,
            },
        });
        foe.hurt(damage, log);
        if hit.healed > 0.0 {
            self.state.hp = own.max_health.min(self.state.hp + hit.healed);
        }
        if foe.has(Trait::Thorny) {
            let damage = (damage * SPIKES).floor();
            if damage > 0.0 {
                log.push(LogEntry::Spikes { damage });
                self.hurt_player(foe, damage, log);
            }
        }
        if skill.is_some() && strength >= SCATTERING && foe.minions > 0 {
            foe.minions = 0;
            log.push(LogEntry::Dispel);
        }
    }
}
