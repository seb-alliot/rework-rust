//! A climb while an action is played on it.
use super::{
    Action, Refusal, Step, Surroundings,
    notices::Notice,
    state::{ClimbState, Phase, Place},
};
use crate::{
    chance::{SeededRng, js_numbers::rounded},
    tower::{
        choices::{Heat, Mood, Perk},
        numbers::stats::{ClimbStats, climb_stats},
        rules::ClimbRules,
    },
};

/// The rooms of a floor after which the difficulty stops rising: only the
/// great drawn floors have more.
const MOST_DEPTH_OF_FLOOR: i32 = 20;

const FLOODED_SPEED: f64 = 0.8;
const BLESSED_HEAL: f64 = 1.25;
/// What is left of a heal for who chose it.
pub const FAMINE_HEAL: f64 = 0.5;

pub(super) struct Play<'a> {
    pub state: ClimbState,
    pub floor: i32,
    pub is_dead: bool,
    pub luck: SeededRng,
    pub rules: ClimbRules,
    pub around: Surroundings<'a>,
}

/// The numbers of the player, without the mood of the floor.
pub fn climb_stats_of(climb: &ClimbState) -> ClimbStats {
    climb_stats(&climb.base, &climb.gear, &climb.blessings)
}

/// The same in a fight, slowed down by water.
pub fn fighting_stats_of(climb: &ClimbState) -> ClimbStats {
    let mut stats = climb_stats_of(climb);
    if mood_of(climb) == Mood::Flooded {
        stats.core.speed = rounded(stats.core.speed * FLOODED_SPEED).max(1.0);
    }
    stats
}

/// The mood of the floor the climb is on.
pub fn mood_of(climb: &ClimbState) -> Mood {
    let place = climb.map.as_ref();
    place.map_or(Mood::None, |place| place.layout.mood)
}

/// What the strength of the monsters, the gold and the prices follow at `floor`.
pub fn level_of(climb: &ClimbState, floor: i32) -> i32 {
    let place = climb.map.as_ref();
    place.map_or(floor, |place| place.level(floor))
}

/// The rooms explored, or the doors opened without any map: it settles the
/// ranking of two climbs at the same height.
pub fn rooms_explored(climb: &ClimbState) -> i32 {
    match &climb.map {
        Some(place) => Ord::max(0, place.depth.unwrap_or(1) - 1),
        None => climb.floors_cleared,
    }
}

/// Marks what the clan of the player already conquered on the floor just
/// reached: those rooms are crossed as if done, and the exit opens by itself.
pub fn apply_clan_conquests(climb: &mut ClimbState, room_ids: &[String]) {
    let Some(place) = climb.map.as_mut() else {
        return;
    };
    let known = room_ids.iter().filter(|id| place.layout.room(id).is_some());
    place.conquered = known.cloned().collect();
    for id in &place.conquered {
        let is_exit = place.layout.room(id).is_none_or(|room| room.kind.is_exit());
        if !is_exit && !place.cleared.contains(id) {
            place.cleared.push(id.clone());
        }
    }
    // The ways offered now tell what is already won.
    if place.entry_choices.is_empty() {
        climb.moves = place.moves();
    }
}

impl Place {
    /// The difficulty here, `otherwise` for a climb older than the depth.
    pub(super) fn level(&self, otherwise: i32) -> i32 {
        let depth = self.depth.unwrap_or(otherwise);
        let (Some(base), Some(start)) = (self.floor_base, self.floor_start) else {
            return depth;
        };
        base + Ord::clamp(depth - start, 0, MOST_DEPTH_OF_FLOOR)
    }

    pub(super) fn clear(&mut self) {
        if !self.cleared.contains(&self.pos) {
            self.cleared.push(self.pos.clone());
        }
    }
}

impl<'a> Play<'a> {
    pub fn on(mut state: ClimbState, floor: i32, around: Surroundings<'a>) -> Self {
        state.notice = None;
        state.burned = 0.0;
        state.weather = None;
        state.ghost_taken = None;
        state.fountain_delta = 0.0;
        Self {
            luck: SeededRng::new(state.rng),
            rules: state.rules.as_ref().unwrap_or(around.rules).clone(),
            state,
            floor,
            is_dead: false,
            around,
        }
    }

    pub fn act(mut self, action: &Action) -> Result<Step, Refusal> {
        if self.state.phase == Phase::Combat {
            if *action == Action::Auto {
                self.fight_alone()?;
            } else {
                self.fight(action)?;
            }
        } else if *action == Action::Potion {
            // Also drunk between two fights, without losing a turn.
            let hp = self.drink_potion()?;
            self.state.notice = Some(Notice::Potion { hp });
        } else {
            self.choose(action)?;
        }
        self.state.rng = self.luck.state;
        Ok(Step {
            state: self.state,
            floor: self.floor,
            is_dead: self.is_dead,
        })
    }

    fn choose(&mut self, action: &Action) -> Result<(), Refusal> {
        match (self.state.phase, action) {
            (Phase::Doors, Action::Door(place)) => self.go_on(*place),
            (Phase::Entry, Action::Door(place)) => self.enter_by(*place),
            (Phase::Event, Action::Event(option)) => self.settle_event(*option),
            (Phase::Mercenary, action) => self.meet_mercenary(action),
            (Phase::Mentor, action) => self.meet_mentor(action),
            (Phase::Toll, action) => self.meet_toll(action),
            (Phase::Fountain, action) => self.meet_fountain(action),
            (Phase::Oracle, action) => self.meet_oracle(action),
            (Phase::Merchant, action) => self.meet_merchant(action),
            (Phase::Loot, action) => self.settle_loot(action),
            (Phase::Blessing, Action::Bless(place)) => self.receive_blessing(*place),
            _ => Err(Refusal::WrongPhase),
        }
    }

    pub fn stats(&self) -> ClimbStats {
        climb_stats_of(&self.state)
    }

    pub fn full_health(&self) -> f64 {
        self.stats().core.max_health
    }

    /// The numbers of the player in a fight, slowed down by water.
    pub fn fighting_stats(&self) -> ClimbStats {
        fighting_stats_of(&self.state)
    }

    pub fn mood(&self) -> Mood {
        mood_of(&self.state)
    }

    pub fn has_heat(&self, heat: Heat) -> bool {
        self.state.heat.contains(&heat)
    }

    pub fn has_perk(&self, perk: Perk) -> bool {
        let relic = self.state.gear.relic.as_ref();
        relic.is_some_and(|relic| relic.perk == Some(perk))
    }

    /// What the strength of the monsters, the gold and the prices follow.
    pub fn level(&self) -> i32 {
        level_of(&self.state, self.floor)
    }

    /// Gives back a share of the full health, and gives how much it was.
    pub fn heal(&mut self, share: f64) -> f64 {
        let full = self.full_health();
        let before = self.state.hp;
        let mut share = share;
        if self.mood() == Mood::Blessed {
            share *= BLESSED_HEAL;
        }
        if self.has_heat(Heat::Famine) {
            share *= FAMINE_HEAL;
        }
        self.state.hp = full.min(before + (full * share).floor());
        self.state.hp - before
    }

    /// Takes some health without ever finishing the player off.
    pub fn wound(&mut self, share: f64) -> f64 {
        let damage = (self.full_health() * share).floor().max(1.0);
        let before = self.state.hp;
        self.state.hp = (before - damage).max(1.0);
        before - self.state.hp
    }

    /// Changes what the player wears or received: more full health heals as
    /// much.
    pub fn change_health(&mut self, change: impl FnOnce(&mut ClimbState)) {
        let before = self.full_health();
        change(&mut self.state);
        let after = self.full_health();
        let healed = self.state.hp + (after - before).max(0.0);
        self.state.hp = after.min(healed).max(1.0);
    }

    pub fn drink_potion(&mut self) -> Result<f64, Refusal> {
        if self.state.potions <= 0 {
            return Err(Refusal::NoPotion);
        }
        if self.state.hp >= self.full_health() {
            return Err(Refusal::HpFull);
        }
        self.state.potions -= 1;
        let percent = f64::from(self.rules.merchant.potion_heal_percent);
        Ok(self.heal(percent / 100.0))
    }

    pub fn pay(&mut self, price: f64) -> Result<(), Refusal> {
        if self.state.gold < price {
            return Err(Refusal::NoGold);
        }
        self.state.gold -= price;
        Ok(())
    }
}
