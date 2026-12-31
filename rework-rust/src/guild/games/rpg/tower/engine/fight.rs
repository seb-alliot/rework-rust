//! A turn of a fight.
use super::{
    Action, Refusal,
    encounter::Encounter,
    notices::{LogEntry, Notice},
    play::{Play, climb_stats_of},
    state::{ClimbState, Phase},
};
use crate::{
    chance::js_numbers::rounded,
    fighters::attack::through,
    tower::{
        choices::{FoeRank, Mechanic},
        numbers::{foes::RAGE_THRESHOLD, stats::ClimbStats},
    },
};

/// What a guard gives back.
const GUARD_HEAL: f64 = 0.05;
const GUARD: f64 = 2.0;
/// The share of the gold lost by fleeing.
const FLEEING: f64 = 0.25;
/// The share of the attack of the player a mercenary strikes with.
const ALLY: f64 = 0.35;

/// Under this share of its health, some guardians recover and grow, once.
const PHASE_THRESHOLD: f64 = 0.5;
const PHASE_HEAL: f64 = 0.2;
const PHASE_GROWTH: f64 = 1.25;

/// Under this share of their health, the player takes the fight back: to
/// drink, to heal or to flee in time.
const AUTO_STOP: f64 = 0.35;
const MOST_AUTO_TURNS: i32 = 40;

/// A wounded guardian may recover once, then rages.
fn change_phase(foe: &mut Encounter, log: &mut Vec<LogEntry>) {
    let has_phases = foe.mechanic == Some(Mechanic::Phases) && !foe.is_phased;
    if has_phases && foe.is_under(PHASE_THRESHOLD) {
        foe.is_phased = true;
        foe.recover(rounded(foe.max_health * PHASE_HEAL));
        foe.attack = rounded(foe.attack * PHASE_GROWTH);
        foe.defense = rounded(foe.defense * PHASE_GROWTH);
        log.push(LogEntry::Phase);
    }
    let may_rage = foe.rank == FoeRank::Boss && !foe.is_enraged;
    if may_rage && foe.is_under(RAGE_THRESHOLD) {
        foe.is_enraged = true;
        log.push(LogEntry::Enrage);
    }
}

/// Neither a guardian, nor a trial, nor an ambush can be fled from.
pub const fn may_flee(climb: &ClimbState, foe: &Encounter) -> bool {
    !matches!(foe.rank, FoeRank::Boss) && climb.trial.is_none() && !foe.is_ambush
}

/// Whether the player has too little health left to let the fight go on by itself.
pub fn is_too_weak_for_auto(climb: &ClimbState) -> bool {
    climb.hp < climb_stats_of(climb).core.max_health * AUTO_STOP
}

impl Play<'_> {
    /// Plays a turn. Gives whether the fight is over.
    pub fn fight(&mut self, action: &Action) -> Result<bool, Refusal> {
        let mut foe = self.state.encounter.take().ok_or(Refusal::WrongPhase)?;
        let stats = self.fighting_stats();
        let mut log = Vec::new();
        // A posture only lasts one blow.
        foe.defense_multiplier = 1.0;

        let flees = *action == Action::Flee;
        if flees {
            if !may_flee(&self.state, &foe) {
                return Err(Refusal::NoFlee);
            }
            self.foe_strikes(&mut foe, &stats.core, &mut log);
        } else {
            self.player_turn(&mut foe, action, &stats, &mut log)?;
            change_phase(&mut foe, &mut log);
            // The mercenary strikes after the player, before the monster.
            if self.state.has_ally && foe.health > 0.0 {
                let damage = stats.core.attack * ALLY * through(foe.defense);
                let damage = rounded(damage).max(1.0);
                log.push(LogEntry::Ally { damage });
                foe.hurt(damage, &mut log);
            }
            if foe.health > 0.0 && self.state.hp > 0.0 {
                self.foe_strikes(&mut foe, &stats.core, &mut log);
            }
        }
        foe.keep(log);

        // Falling comes first: a monster killed by the thorns of its last blow
        // doesn't keep the player standing.
        if self.state.hp <= 0.0 {
            self.is_dead = true;
            self.state.encounter = Some(foe);
            return Ok(true);
        }
        if foe.health <= 0.0 {
            self.win(foe);
            return Ok(true);
        }
        if flees {
            let lost = (self.state.gold * FLEEING).floor();
            self.state.gold -= lost;
            self.step_back();
            self.state.notice = Some(Notice::Fled { gold: lost });
            self.advance();
            return Ok(true);
        }
        self.state.encounter = Some(foe);
        Ok(false)
    }

    fn player_turn(
        &mut self,
        foe: &mut Encounter,
        action: &Action,
        stats: &ClimbStats,
        log: &mut Vec<LogEntry>,
    ) -> Result<(), Refusal> {
        match action {
            Action::Attack => self.player_strikes(foe, &stats.core, None, log),
            Action::Defend => {
                foe.defense_multiplier = GUARD;
                foe.riposte = true;
                let hp = self.heal(GUARD_HEAL);
                log.push(LogEntry::Defend { hp });
            }
            Action::Potion => {
                let hp = self.drink_potion()?;
                log.push(LogEntry::Potion { hp });
            }
            Action::Skill(id) => self.use_skill(foe, id, stats, log)?,
            _ => return Err(Refusal::WrongPhase),
        }
        // Each action of the player brings every skill closer.
        for turns in foe.cooldowns.values_mut() {
            *turns = Ord::max(0, *turns - 1);
        }
        Ok(())
    }

    fn use_skill(
        &mut self,
        foe: &mut Encounter,
        id: &str,
        stats: &ClimbStats,
        log: &mut Vec<LogEntry>,
    ) -> Result<(), Refusal> {
        let skill = self.state.skills.iter().find(|skill| skill.id == id);
        let skill = skill.ok_or(Refusal::BadChoice)?.clone();
        if !foe.is_ready(id) {
            return Err(Refusal::SkillCooldown);
        }
        let wait = Ord::max(1, skill.cooldown_turns - stats.shorter_wait);
        foe.cooldowns.insert(skill.id.clone(), wait);
        let effect = &skill.effect;
        if let Some(guard) = effect.defense_multiplier.filter(|guard| *guard > 0.0) {
            foe.defense_multiplier = guard;
        }
        if effect.evade_next_attack == Some(true) {
            foe.evade = true;
        }
        if let Some(share) = effect.heal_percent {
            let hp = self.heal(share);
            if hp > 0.0 {
                log.push(LogEntry::Heal { hp });
            }
        }
        if effect.damage_multiplier > 0.0 {
            self.player_strikes(foe, &stats.core, Some(&skill), log);
        } else {
            log.push(LogEntry::Support {
                name: skill.name,
                emoji: skill.emoji,
            });
        }
        Ok(())
    }

    /// Fights a plain monster until it falls or the player gets weak.
    pub fn fight_alone(&mut self) -> Result<(), Refusal> {
        let rank = self.state.encounter.as_ref().map(|foe| foe.rank);
        if rank != Some(FoeRank::Combat) || is_too_weak_for_auto(&self.state) {
            return Err(Refusal::NoAuto);
        }
        for _ in 0..MOST_AUTO_TURNS {
            let action = self.next_blow();
            // The next wave of a trial is another fight too.
            let is_over = self.fight(&action)?;
            let is_weak = is_too_weak_for_auto(&self.state);
            if is_over || self.state.phase != Phase::Combat || is_weak {
                break;
            }
        }
        Ok(())
    }

    /// On guard before a heavy blow, else the strongest skill that is ready.
    fn next_blow(&self) -> Action {
        let Some(foe) = &self.state.encounter else {
            return Action::Attack;
        };
        if foe.is_charging {
            return Action::Defend;
        }
        let mut best: Option<(&str, f64)> = None;
        for skill in &self.state.skills {
            let strength = skill.effect.damage_multiplier;
            let is_better = best.is_none_or(|(_, best)| strength > best);
            if strength > 1.0 && foe.is_ready(&skill.id) && is_better {
                best = Some((&skill.id, strength));
            }
        }
        best.map_or(Action::Attack, |(id, _)| Action::Skill(id.to_string()))
    }
}
