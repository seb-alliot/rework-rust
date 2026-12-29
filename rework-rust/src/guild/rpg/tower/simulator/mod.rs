//! A balance check: a player goes up again and again with the real engine, to
//! tell how high one climbs, where one dies and what one earns
//! (`rpgTowerSim.ts`). A real player does a bit better or worse.
mod player;

use std::collections::BTreeMap;

use serde::Serialize;

use super::{
    choices::{FloorsAfter, Heat},
    engine::{NewClimb, Step, Surroundings, new_climb, play, rooms_explored, state::ClimbState},
    map::{Card, Floor, cards, drawn_floors, played_card},
    numbers::{
        foes::FoePool,
        shards::{Outcome, kept_shards},
        skills::TowerSkill,
        stats::CoreStats,
    },
    rules::ClimbRules,
};
use crate::chance::{
    SeededRng,
    js_numbers::{as_js, rounded},
};

pub const MOST_RUNS: i32 = 200;
/// A climb stops there even when the player still stands.
const MOST_FLOORS: i32 = 60;
const MOST_STEPS: i32 = 4000;
const KILLERS_SHOWN: usize = 5;

pub struct Simulation {
    pub base: CoreStats,
    pub skills: Vec<TowerSkill>,
    pub potions: i32,
    pub rules: ClimbRules,
    pub foes: FoePool,
    pub drawings: Vec<Floor>,
    pub heat: Vec<Heat>,
    /// The share of the shards kept after a death, as a percentage.
    pub kept_when_dead: i32,
    pub runs: i32,
    pub seed: i32,
}

#[derive(Debug, Serialize)]
pub struct DeathsAt {
    pub floor: i32,
    pub deaths: i32,
}

#[derive(Debug, Serialize)]
pub struct Killer {
    pub name: String,
    pub deaths: i32,
}

/// How many climbs reached a drawing, crossed it or ended there.
#[derive(Debug, Serialize)]
pub struct CardFate {
    pub index: usize,
    pub floor: i32,
    pub variant: String,
    pub chance: i32,
    pub name: String,
    pub arrivals: i32,
    pub cleared: i32,
    pub deaths: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Findings {
    pub runs: i32,
    #[serde(serialize_with = "as_js")]
    pub average_floor: f64,
    pub median_floor: i32,
    pub best_floor: i32,
    #[serde(serialize_with = "as_js")]
    pub average_rooms: f64,
    #[serde(serialize_with = "as_js")]
    pub average_shards: f64,
    /// The climbs stopped by the limits rather than by a death.
    pub capped: i32,
    pub deaths_by_floor: Vec<DeathsAt>,
    pub top_killers: Vec<Killer>,
    pub cards: Vec<CardFate>,
}

struct Climb {
    state: ClimbState,
    /// Who ended it.
    killer: Option<String>,
}

impl Simulation {
    /// Heavy: call it out of the threads that answer the requests.
    pub fn run(&self) -> Findings {
        let runs = Ord::clamp(self.runs, 1, MOST_RUNS);
        let mut floors = Vec::new();
        let mut rooms = Vec::new();
        let mut shards = Vec::new();
        let mut deaths: BTreeMap<i32, i32> = BTreeMap::new();
        let mut killers: Vec<Killer> = Vec::new();
        let mut fates = self.unmet_cards();
        for run in 1..=runs {
            let step = run.wrapping_mul(0x9e37_79b1_u32.cast_signed());
            let seed = self.seed.wrapping_add(step);
            let Climb { state, killer } = self.climb(seed);
            let reached = state.floors_cleared;
            self.follow(&mut fates, reached, seed, killer.is_some());
            floors.push(reached);
            rooms.push(f64::from(rooms_of(&state)));
            let Some(killer) = killer else {
                shards.push(state.shards);
                continue;
            };
            let dead = Outcome::Dead {
                kept: self.kept_when_dead,
            };
            shards.push(kept_shards(state.shards, dead));
            *deaths.entry(reached + 1).or_default() += 1;
            match killers.iter_mut().find(|known| known.name == killer) {
                Some(known) => known.deaths += 1,
                None => killers.push(Killer {
                    name: killer,
                    deaths: 1,
                }),
            }
        }
        let average_floor = average(floors.iter().copied().map(f64::from));
        floors.sort_unstable();
        // The first met stays before those as deadly.
        killers.sort_by_key(|killer| std::cmp::Reverse(killer.deaths));
        killers.truncate(KILLERS_SHOWN);
        let died = Iterator::sum::<i32>(deaths.values());
        Findings {
            runs,
            average_floor,
            median_floor: floors.get(floors.len() / 2).copied().unwrap_or(0),
            best_floor: floors.last().copied().unwrap_or(0),
            average_rooms: average(rooms.into_iter()),
            average_shards: average(shards.into_iter()),
            capped: runs - died,
            deaths_by_floor: deaths
                .into_iter()
                .map(|(floor, deaths)| DeathsAt { floor, deaths })
                .collect(),
            top_killers: killers,
            cards: fates,
        }
    }

    fn climb(&self, seed: i32) -> Climb {
        let mut mind = SeededRng::new(seed ^ 0x2545_f491);
        let mut state = new_climb(NewClimb {
            base: self.base,
            skills: self.skills.clone(),
            skill_pool: Vec::new(),
            heat: self.heat.clone(),
            potions: self.potions,
            gold: 0.0,
            fortune: 0.0,
            seed,
            luck_seed: None,
            rules: self.rules.clone(),
            floor: Some(self.rules.floor_at(&self.drawings, 1, seed)),
        });
        let around = Surroundings {
            rules: &self.rules,
            foes: &self.foes,
            drawings: &self.drawings,
        };
        let mut floor = 1;
        for _ in 0..MOST_STEPS {
            if state.floors_cleared >= MOST_FLOORS {
                break;
            }
            let action = player::chosen_action(&state, &mut mind);
            let spare = || play(&state, floor, &player::spare_action(&state), around);
            let Ok(step) = play(&state, floor, &action, around).or_else(|_| spare()) else {
                break;
            };
            let Step {
                state: next,
                floor: reached,
                is_dead,
            } = step;
            state = next;
            floor = reached;
            if is_dead {
                let foe = state.encounter.as_ref();
                let killer = foe.map_or_else(|| "?".to_string(), |foe| foe.name.clone());
                return Climb {
                    state,
                    killer: Some(killer),
                };
            }
        }
        Climb {
            state,
            killer: None,
        }
    }

    fn unmet_cards(&self) -> Vec<CardFate> {
        let known = cards(&self.drawings).into_iter().zip(&self.drawings);
        let fate = |(index, (card, drawing)): (usize, (Card, &Floor))| CardFate {
            index,
            floor: card.floor,
            variant: card.variant,
            chance: card.chance,
            name: drawing.name.clone(),
            arrivals: 0,
            cleared: 0,
            deaths: 0,
        };
        known.enumerate().map(fate).collect()
    }

    /// Counts a climb on each drawing it reached: which variant was drawn only
    /// depends on its seed.
    fn follow(&self, fates: &mut [CardFate], cleared: i32, seed: i32, is_dead: bool) {
        let drawn = i32::try_from(drawn_floors(&self.drawings)).unwrap_or(i32::MAX);
        let is_looping = self.rules.floors_after == FloorsAfter::Loop;
        for reached in 1..=cleared + 1 {
            if reached > drawn && !is_looping {
                break;
            }
            let card = played_card(&self.drawings, reached, seed);
            let Some(fate) = card.and_then(|card| fates.get_mut(card)) else {
                break;
            };
            fate.arrivals += 1;
            if reached <= cleared {
                fate.cleared += 1;
            } else if is_dead {
                fate.deaths += 1;
            }
        }
    }
}

/// A climb of doors counts no room here.
fn rooms_of(climb: &ClimbState) -> i32 {
    if climb.map.is_some() {
        rooms_explored(climb)
    } else {
        0
    }
}

/// To the nearest tenth.
fn average(numbers: impl ExactSizeIterator<Item = f64>) -> f64 {
    let count = u32::try_from(numbers.len()).unwrap_or(u32::MAX);
    let sum = numbers.fold(0.0, |sum, number| sum + number);
    rounded(sum / f64::from(count) * 10.0) / 10.0
}
