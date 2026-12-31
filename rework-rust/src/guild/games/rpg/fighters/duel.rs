//! A fight that plays by itself, one blow each: against a monster (`simulateDuel` of
//! `rpgDuel.ts`) or another player (`runDuel` of `rpgArenaService.ts`).
use super::{classes::Skill, combatant::Fights};
use crate::chance::SeededRng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The player who asked for the fight.
    First,
    Second,
}

/// A blow, and the health it leaves both sides with.
#[derive(Clone, Copy, Debug)]
pub struct Turn<'a> {
    pub side: Side,
    pub damage: f64,
    pub is_critical: bool,
    /// `None` for a plain blow.
    pub skill: Option<&'a Skill>,
    pub first_health: f64,
    pub second_health: f64,
}

#[derive(Debug)]
pub struct DuelEnd<'a> {
    pub turns: Vec<Turn<'a>>,
    /// Both above zero when the turns ran out.
    pub first_health: f64,
    pub second_health: f64,
}

impl DuelEnd<'_> {
    /// The damage of the blows of `side`: neither the thorns nor the heals count.
    pub fn dealt_by(&self, side: Side) -> f64 {
        let blows = self.turns.iter().filter(|turn| turn.side == side);
        blows.fold(0.0, |sum, turn| sum + turn.damage)
    }
}

/// One side while it fights.
struct Standing<'a> {
    fighter: &'a dyn Fights,
    best_skill: Option<&'a Skill>,
    health: f64,
    wait: i32,
}

impl<'a> Standing<'a> {
    fn of(fighter: &'a dyn Fights, health: f64) -> Self {
        Self {
            fighter,
            best_skill: fighter.best_skill(),
            health,
            wait: 0,
        }
    }

    fn rest(&mut self) {
        self.wait = Ord::max(0, self.wait - 1);
    }
}

pub trait Duel {
    /// Blows of both sides together.
    const MOST_TURNS: usize = 40;
    /// Whether the skill of a side comes back during the turns of the other too.
    const RESTS_EVERY_TURN: bool;

    fn first(&self) -> &dyn Fights;
    fn second(&self) -> &dyn Fights;

    /// What both start with: all of their health.
    fn healths(&self) -> (f64, f64) {
        let full = |fighter: &dyn Fights| fighter.statistics().max_health;
        (full(self.first()), full(self.second()))
    }

    fn run(&self, luck: &mut SeededRng) -> DuelEnd<'_> {
        let (first_health, second_health) = self.healths();
        let mut first = Standing::of(self.first(), first_health);
        let mut second = Standing::of(self.second(), second_health);
        let (own, other) = (first.fighter.statistics(), second.fighter.statistics());
        // The fastest strikes first.
        let mut side = if own.speed >= other.speed {
            Side::First
        } else {
            Side::Second
        };
        let mut turns = Vec::new();
        while turns.len() < Self::MOST_TURNS && first.health > 0.0 && second.health > 0.0 {
            let (striking, struck, numbers, target) = match side {
                Side::First => (&mut first, &mut second, &own, &other),
                Side::Second => (&mut second, &mut first, &other, &own),
            };
            let skill = striking.best_skill.filter(|_| striking.wait == 0);
            let hit = striking.fighter.blow(skill, target, 1.0, luck);
            struck.health = (struck.health - hit.damage).max(0.0);
            if hit.healed > 0.0 {
                striking.health = numbers.max_health.min(striking.health + hit.healed);
            }
            // The thorns answer even a blow that kills.
            if hit.reflected > 0.0 {
                striking.health = (striking.health - hit.reflected).max(0.0);
            }
            match skill {
                Some(skill) => striking.wait = skill.cooldown_turns,
                None => striking.rest(),
            }
            if Self::RESTS_EVERY_TURN {
                struck.rest();
            }
            turns.push(Turn {
                side,
                damage: hit.damage,
                is_critical: hit.is_critical,
                skill,
                first_health: first.health,
                second_health: second.health,
            });
            side = match side {
                Side::First => Side::Second,
                Side::Second => Side::First,
            };
        }
        DuelEnd {
            turns,
            first_health: first.health,
            second_health: second.health,
        }
    }
}
