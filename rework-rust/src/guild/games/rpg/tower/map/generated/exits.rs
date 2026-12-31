//! What closes a generated floor, and what opens it.
use super::Building;
use crate::tower::{
    choices::RoomKind,
    map::floor::{Floor, Room},
};

/// The keys of the sealed stairs, or the seals of a gate.
const LOCKS: usize = 2;

const MOST_STEPS: usize = 40;
const MOST_TOLL: i32 = 10_000;

impl Building {
    /// Puts an exit of one square above the end of the path, then often a
    /// campfire at that end.
    pub(super) fn close(&mut self, (x, y): (i32, i32), floor: i32) {
        if self.exit != RoomKind::Boss {
            let steps = Ord::min(self.path.len() + 4, MOST_STEPS);
            self.put(Room {
                collapse_steps: i32::try_from(steps).unwrap_or(i32::MAX),
                toll_gold: Ord::min(30 + floor.max(1).saturating_mul(4), MOST_TOLL),
                ..Room::at(x, y - 1, self.exit)
            });
        }
        let has_campfire = self.used.contains_key(&RoomKind::Campfire);
        if self.luck.happens(0.5) && !has_campfire {
            self.used.insert(RoomKind::Campfire, 1);
            self.put(Room::at(x, y, RoomKind::Campfire));
        }
    }

    /// Hides keys on elites or in chests, or puts seals with their guards.
    pub(super) fn lock_exit(&mut self) {
        use RoomKind::*;
        let has_keys = self.exit == Stairs;
        if !has_keys && self.exit != Gate {
            return;
        }
        let best = self.places(|room| has_keys && matches!(room.kind, Elite | Chest));
        let others = self.places(|room| matches!(room.kind, Monster | Empty));
        let mut chosen = Vec::with_capacity(LOCKS);
        for mut pool in [best, others] {
            while chosen.len() < LOCKS && !pool.is_empty() {
                chosen.push(pool.remove(self.luck.below(pool.len())));
            }
        }
        for (x, y) in chosen {
            let is_chest = self.at(x, y).is_some_and(|room| room.kind == Chest);
            let kind = match (has_keys, is_chest) {
                (false, _) => Seal,
                (true, true) => Chest,
                (true, false) => Elite,
            };
            self.put(Room {
                has_key: has_keys,
                ..Room::at(x, y, kind)
            });
        }
    }
}

/// Whether every room can be reached and what opens the exit is there.
pub(super) fn can_be_left(floor: &Floor) -> bool {
    let locks = floor.locks(&[]);
    let has_locks = match floor.exit().map(|exit| exit.kind) {
        Some(RoomKind::Stairs) => locks.keys_needed > 0,
        Some(RoomKind::Gate) => locks.seals_needed > 0,
        Some(_) => true,
        None => false,
    };
    has_locks && floor.distances().len() == floor.rooms.len()
}
