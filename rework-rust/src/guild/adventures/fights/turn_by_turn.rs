//! A fight a player leads themselves, one action after the other (`startFightSession` of
//! `rpgPanelService.ts`). Nothing here touches the database.
use entities_games::rpg_item::Model as Item;
use guild_progression::worth::Fighter;
use guild_rpg::{
    chance::SeededRng,
    fighters::{classes::Skill, combatant::Fights},
};

use super::creatures::Foe;

/// What multiplies the defense of someone on guard.
const ON_GUARD: f64 = 2.0;

/// What the player does of their turn.
pub enum Action<'a> {
    Attack,
    Defend,
    /// The skill of this identifier.
    Use(&'a str),
    /// The potion taken out of the bag, `None` when there was none left.
    Drink(Option<&'a Item>),
}

/// What happened, for who tells it.
#[derive(Clone, Debug)]
pub enum Event {
    Struck {
        /// `None` for a plain blow.
        skill: Option<Skill>,
        damage: f64,
        is_critical: bool,
    },
    /// A skill that strikes nobody.
    Helped(Skill),
    Guarded,
    Drank {
        potion: String,
        health: i32,
    },
    NoPotion,
    /// The blow of the creature found nobody.
    Evaded,
    StruckBack {
        damage: f64,
        is_critical: bool,
    },
    Thorns {
        damage: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    GoesOn,
    Won,
    Lost,
}

pub struct Bout {
    fighter: Fighter,
    foe: Foe,
    pub health: f64,
    pub foe_health: f64,
    started_with: f64,
    /// The thorns included.
    pub dealt: f64,
    pub taken: f64,
    /// The turns before each skill comes back, in the same order.
    waits: Vec<i32>,
    is_evading: bool,
}

impl Bout {
    pub fn new(fighter: Fighter, foe: Foe, health: i32) -> Self {
        let health = f64::from(health).min(fighter.statistics.max_health);
        Self {
            waits: vec![0; fighter.skills.len()],
            foe_health: foe.statistics().max_health,
            fighter,
            foe,
            health,
            started_with: health,
            dealt: 0.0,
            taken: 0.0,
            is_evading: false,
        }
    }

    pub const fn most_health(&self) -> f64 {
        self.fighter.statistics.max_health
    }

    pub fn most_foe_health(&self) -> f64 {
        self.foe.statistics().max_health
    }

    /// The health won or lost since the fight began.
    pub fn change(&self) -> f64 {
        self.health - self.started_with
    }

    /// The skills, each with the turns before it comes back.
    pub fn skills(&self) -> impl Iterator<Item = (&Skill, i32)> {
        self.fighter.skills.iter().zip(self.waits.iter().copied())
    }

    /// Plays one turn: the action, then the answer of the creature. `None`, and no turn
    /// used, for a skill that isn't there or not yet back.
    pub fn play(
        &mut self,
        action: &Action<'_>,
        luck: &mut SeededRng,
    ) -> Option<(Vec<Event>, Standing)> {
        let mut events = Vec::with_capacity(3);
        // A stance lasts one turn.
        let mut guard = 1.0;
        let mut used = None;
        match action {
            Action::Attack => events.push(self.strike(None, luck)),
            Action::Defend => {
                guard = ON_GUARD;
                events.push(Event::Guarded);
            }
            Action::Use(id) => {
                let at = self.fighter.skills.iter().position(|one| one.id == *id)?;
                if self.waits[at] > 0 {
                    return None;
                }
                let skill = self.fighter.skills[at];
                let effect = &skill.effect;
                self.waits[at] = skill.cooldown_turns;
                used = Some(at);
                guard = effect.defense_multiplier.unwrap_or(guard);
                self.is_evading |= effect.evade_next_attack == Some(true);
                if let Some(share) = effect.heal_percent {
                    self.heal((self.most_health() * share).floor());
                }
                events.push(if effect.damage_multiplier > 0.0 {
                    self.strike(Some(skill), luck)
                } else {
                    Event::Helped(skill)
                });
            }
            Action::Drink(Some(potion)) => {
                self.heal(f64::from(potion.hp_restore));
                events.push(Event::Drank {
                    potion: potion.name.clone(),
                    health: potion.hp_restore,
                });
            }
            Action::Drink(None) => events.push(Event::NoPotion),
        }
        for (at, wait) in self.waits.iter_mut().enumerate() {
            if Some(at) != used {
                *wait = Ord::max(0, *wait - 1);
            }
        }
        if self.foe_health > 0.0 {
            self.answer(guard, &mut events, luck);
        }
        // The thorns may win a fight that the same blow would have lost.
        let standing = if self.foe_health <= 0.0 {
            Standing::Won
        } else if self.health <= 0.0 {
            Standing::Lost
        } else {
            Standing::GoesOn
        };
        Some((events, standing))
    }

    fn strike(&mut self, skill: Option<Skill>, luck: &mut SeededRng) -> Event {
        let target = self.foe.statistics();
        let hit = self.fighter.blow(skill.as_ref(), &target, 1.0, luck);
        self.foe_health = (self.foe_health - hit.damage).max(0.0);
        self.dealt += hit.damage;
        if hit.healed > 0.0 {
            self.heal(hit.healed);
        }
        Event::Struck {
            skill,
            damage: hit.damage,
            is_critical: hit.is_critical,
        }
    }

    fn answer(&mut self, guard: f64, events: &mut Vec<Event>, luck: &mut SeededRng) {
        if std::mem::take(&mut self.is_evading) {
            events.push(Event::Evaded);
            return;
        }
        let target = self.fighter.statistics;
        let hit = self.foe.blow(None, &target, guard, luck);
        self.health = (self.health - hit.damage).max(0.0);
        self.taken += hit.damage;
        events.push(Event::StruckBack {
            damage: hit.damage,
            is_critical: hit.is_critical,
        });
        if hit.reflected > 0.0 {
            self.foe_health = (self.foe_health - hit.reflected).max(0.0);
            self.dealt += hit.reflected;
            events.push(Event::Thorns {
                damage: hit.reflected,
            });
        }
    }

    fn heal(&mut self, health: f64) {
        self.health = self.most_health().min(self.health + health);
    }
}
