//! The weather of a floor, that changes with each step of the player.
use std::collections::BTreeSet;

use super::{play::Play, state::Weather};
use crate::tower::{choices::Mood, map::Direction};

/// The rooms explored before the mist lifts. Rooms and not steps: going back
/// and forth doesn't lift it.
const MIST_ROOMS: usize = 8;

impl Play<'_> {
    /// The mist lifts, and the fire reaches one more room: never the one of
    /// the player, the one they go to, nor an entry.
    pub fn change_weather(&mut self, target: &str) {
        let Some(place) = &mut self.state.map else {
            return;
        };
        let explored = place.cleared.iter().filter(|id| {
            let room = place.layout.room(id);
            room.is_some_and(|room| !room.kind.is_entry())
        });
        if place.layout.mood == Mood::Mist && explored.count() >= MIST_ROOMS {
            place.layout.mood = Mood::None;
            place.mist_lifted = true;
            self.state.weather = Some(Weather::MistLifted);
        }
        if place.layout.mood != Mood::Burning {
            return;
        }
        let Some(fire) = &mut place.fire else {
            return;
        };
        let squares = place.layout.squares();
        // In the order of their names, so that the draw is always the same.
        let mut edge = BTreeSet::new();
        for id in fire.iter() {
            for near in place.layout.neighbors(id, &squares) {
                let room = near.room;
                let is_safe = near.direction == Direction::Warp
                    || room.kind.is_entry()
                    || room.id == place.pos
                    || room.id == target
                    || fire.contains(&room.id);
                if !is_safe {
                    edge.insert(room.id.clone());
                }
            }
        }
        if edge.is_empty() {
            return;
        }
        let edge: Vec<String> = edge.into_iter().collect();
        fire.extend(self.luck.pick(&edge).cloned());
    }
}
