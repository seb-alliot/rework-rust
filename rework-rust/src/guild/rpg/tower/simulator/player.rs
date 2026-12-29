//! The player of the simulations: sensible without being subtle. They explore
//! while they have some health to spare, head for the exit otherwise, drink
//! when badly hurt and guard against an announced blow.
use std::collections::{HashMap, VecDeque};

use crate::{
    chance::SeededRng,
    tower::{
        choices::RoomKind,
        engine::{
            Action, climb_stats_of,
            state::{ClimbState, Phase, Place},
        },
        map::Room,
        numbers::skills::TowerSkill,
    },
};

/// The shares of the full health under which they drink, look for a campfire,
/// heal with a skill, and go to a fountain.
const DRINK_BELOW: f64 = 0.35;
const REST_BELOW: f64 = 0.45;
const HEAL_BELOW: f64 = 0.5;
const FOUNTAIN_BELOW: f64 = 0.6;
/// The chance of exploring one more room rather than leaving, in good health.
const EXPLORE: f64 = 0.6;

/// The move that leads to the nearest room `wanted`.
fn step_toward(climb: &ClimbState, place: &Place, wanted: &dyn Fn(&Room) -> bool) -> Option<usize> {
    let start = place.pos.as_str();
    let squares = place.layout.squares();
    let mut came_from: HashMap<&str, &str> = HashMap::from([(start, start)]);
    let mut to_visit = VecDeque::from([start]);
    while let Some(id) = to_visit.pop_front() {
        if id != start && place.layout.room(id).is_some_and(wanted) {
            let mut step = id;
            while let Some(before) = came_from.get(step)
                && *before != start
            {
                step = *before;
            }
            return climb.moves.iter().position(|near| near.room_id == step);
        }
        for near in place.layout.neighbors(id, &squares) {
            let next = near.room.id.as_str();
            // An exit isn't crossed: a sealed one would refuse.
            let is_closed = near.room.kind.is_exit() && !wanted(near.room);
            if !came_from.contains_key(next) && !is_closed {
                came_from.insert(next, id);
                to_visit.push_back(next);
            }
        }
    }
    None
}

fn chosen_move(climb: &ClimbState, luck: &mut SeededRng) -> usize {
    let Some(place) = &climb.map else {
        return 0;
    };
    let locks = place.layout.locks(&place.cleared);
    let open_exit = place.layout.exit().filter(|exit| !locks.hold(exit.kind));
    let is_new = |room: &Room| !place.cleared.contains(&room.id);
    let is_unexplored = |room: &Room| is_new(room) && !room.kind.is_exit();
    let is_fire = |room: &Room| room.kind == RoomKind::Campfire && is_new(room);
    let is_open_exit = |room: &Room| open_exit.is_some_and(|exit| exit.id == room.id);

    let mut wishes: Vec<&dyn Fn(&Room) -> bool> = Vec::with_capacity(4);
    if climb.hp < climb_stats_of(climb).core.max_health * REST_BELOW {
        wishes.push(&is_fire);
    }
    if open_exit.is_none() || luck.happens(EXPLORE) {
        wishes.push(&is_unexplored);
    }
    if open_exit.is_some() {
        wishes.push(&is_open_exit);
    }
    wishes.push(&is_unexplored);
    let mut steps = wishes
        .into_iter()
        .filter_map(|wanted| step_toward(climb, place, wanted));
    steps.next().unwrap_or(0)
}

fn heals(skill: &TowerSkill) -> bool {
    let is_some = |share: Option<f64>| share.is_some_and(|share| share > 0.0);
    is_some(skill.effect.heal_percent) || is_some(skill.effect.lifesteal)
}

fn chosen_blow(climb: &ClimbState) -> Action {
    let full = climb_stats_of(climb).core.max_health;
    let Some(foe) = &climb.encounter else {
        return Action::Attack;
    };
    if climb.hp < full * DRINK_BELOW && climb.potions > 0 {
        return Action::Potion;
    }
    if foe.is_charging {
        return Action::Defend;
    }
    let ready = || climb.skills.iter().filter(|skill| foe.is_ready(&skill.id));
    let healing = ready().find(|skill| heals(skill));
    let healing = healing.filter(|_| climb.hp < full * HEAL_BELOW);
    let striking = || ready().find(|skill| skill.effect.damage_multiplier > 1.0);
    match healing.or_else(striking) {
        Some(skill) => Action::Skill(skill.id.clone()),
        None => Action::Attack,
    }
}

pub fn chosen_action(climb: &ClimbState, luck: &mut SeededRng) -> Action {
    match climb.phase {
        Phase::Doors => Action::Door(chosen_move(climb, luck)),
        Phase::Combat => chosen_blow(climb),
        Phase::Loot => Action::Equip,
        Phase::Blessing => {
            let choices = Ord::max(1, climb.blessing_choices.len());
            Action::Bless(luck.below(choices))
        }
        Phase::Event => Action::Event(1),
        Phase::Mercenary => Action::Hire,
        Phase::Mentor => Action::Learn(0),
        Phase::Entry => {
            let place = climb.map.as_ref();
            let choices = place.map_or(0, |place| place.entry_choices.len());
            Action::Door(luck.below(Ord::max(1, choices)))
        }
        Phase::Toll => Action::Pay,
        Phase::Fountain if climb.hp < climb_stats_of(climb).core.max_health * FOUNTAIN_BELOW => {
            Action::Drink
        }
        Phase::Fountain | Phase::Merchant | Phase::Oracle => Action::Leave,
    }
}

/// When the first action is refused: there is always a way on.
pub const fn spare_action(climb: &ClimbState) -> Action {
    match climb.phase {
        Phase::Combat => Action::Attack,
        Phase::Loot => Action::Discard,
        Phase::Blessing => Action::Bless(0),
        // The careful choice may be impossible: the flasks are full.
        Phase::Event => Action::Event(0),
        Phase::Doors | Phase::Entry => Action::Door(0),
        // Too poor for the toll.
        Phase::Toll => Action::Force,
        Phase::Mercenary | Phase::Mentor | Phase::Fountain | Phase::Merchant | Phase::Oracle => {
            Action::Leave
        }
    }
}
