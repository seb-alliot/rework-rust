//! The ways of a floor: which rooms touch, how far they stand from the
//! entries, and what opens the exit.
use std::collections::VecDeque;

use runique::prelude::HashMap;
use serde::{Deserialize, Serialize};

use super::floor::{Floor, Room};
use crate::tower::choices::RoomKind;

/// The room that holds each square.
pub type Squares<'a> = HashMap<(i32, i32), &'a Room>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    N,
    E,
    S,
    W,
    /// Through a portal.
    #[serde(rename = "WARP")]
    Warp,
}

/// A room beside another, and the way to it.
#[derive(Clone, Copy)]
pub struct Neighbor<'a> {
    pub room: &'a Room,
    pub direction: Direction,
}

/// What opens the sealed exits, found and to find.
#[derive(Clone, Copy)]
pub struct Locks {
    pub keys_found: usize,
    pub keys_needed: usize,
    pub seals_lit: usize,
    pub seals_needed: usize,
}

const STEPS: [(Direction, i32, i32); 4] = [
    (Direction::N, 0, -1),
    (Direction::E, 1, 0),
    (Direction::S, 0, 1),
    (Direction::W, -1, 0),
];

impl Floor {
    pub fn squares(&self) -> Squares<'_> {
        let rooms = self.rooms.iter();
        rooms
            .flat_map(|room| room.squares().map(move |square| (square, room)))
            .collect()
    }

    /// The rooms beside a room, each one once. A portal has its twin among
    /// them: that is what makes it a way.
    pub fn neighbors<'a>(&'a self, id: &str, squares: &Squares<'a>) -> Vec<Neighbor<'a>> {
        let Some(room) = self.room(id) else {
            return Vec::new();
        };
        let mut found: Vec<Neighbor<'a>> = Vec::new();
        let mut add = |near: &'a Room, direction| {
            let is_new = found.iter().all(|known| known.room.id != near.id);
            if near.id != room.id && is_new {
                found.push(Neighbor {
                    room: near,
                    direction,
                });
            }
        };
        for (x, y) in room.squares() {
            for (direction, right, down) in STEPS {
                if let Some(&near) = squares.get(&(x + right, y + down)) {
                    add(near, direction);
                }
            }
        }
        let twin = room.kind.twin();
        let twin = twin.and_then(|kind| self.rooms.iter().find(|room| room.kind == kind));
        if let Some(twin) = twin {
            add(twin, Direction::Warp);
        }
        found
    }

    pub fn entries(&self) -> impl Iterator<Item = &Room> {
        self.rooms.iter().filter(|room| room.kind.is_entry())
    }

    /// Where a climb starts from, else the first entry.
    pub fn start(&self) -> Option<&Room> {
        let mut rooms = self.rooms.iter();
        let start = rooms.find(|room| room.kind == RoomKind::Start);
        start.or_else(|| self.entries().next())
    }

    /// The room that closes the floor.
    pub fn exit(&self) -> Option<&Room> {
        self.rooms.iter().find(|room| room.kind.is_exit())
    }

    /// How many rooms stand between each room and the nearest entry. A room
    /// out of reach is missing.
    pub fn distances(&self) -> HashMap<&str, i32> {
        let squares = self.squares();
        let mut distances: HashMap<&str, i32> = HashMap::new();
        let mut to_visit: VecDeque<&str> = VecDeque::new();
        for entry in self.entries() {
            distances.insert(&entry.id, 0);
            to_visit.push_back(&entry.id);
        }
        while let Some(id) = to_visit.pop_front() {
            let next = distances.get(id).map_or(1, |distance| distance + 1);
            for near in self.neighbors(id, &squares) {
                if !distances.contains_key(near.room.id.as_str()) {
                    distances.insert(&near.room.id, next);
                    to_visit.push_back(&near.room.id);
                }
            }
        }
        distances
    }

    /// The shortest way from a room to another, the last one included.
    pub fn path(&self, from: &str, to: &str) -> Option<Vec<String>> {
        let squares = self.squares();
        let from = self.room(from)?.id.as_str();
        let mut came_from: HashMap<&str, &str> = HashMap::from([(from, from)]);
        let mut to_visit = VecDeque::from([from]);
        while let Some(id) = to_visit.pop_front() {
            if id == to {
                let mut path = Vec::new();
                let mut step = id;
                while step != from {
                    path.push(step.to_string());
                    step = *came_from.get(step)?;
                }
                path.reverse();
                return Some(path);
            }
            for near in self.neighbors(id, &squares) {
                let near = near.room.id.as_str();
                if !came_from.contains_key(near) {
                    came_from.insert(near, id);
                    to_visit.push_back(near);
                }
            }
        }
        None
    }

    /// A key or a seal counts as soon as its room is cleared.
    pub fn locks(&self, cleared: &[String]) -> Locks {
        let is_cleared = |room: &&Room| cleared.contains(&room.id);
        let keys = || {
            let rooms = self.rooms.iter();
            rooms.filter(|room| room.has_key && room.kind.may_hold_key())
        };
        let seals = || {
            let rooms = self.rooms.iter();
            rooms.filter(|room| room.kind == RoomKind::Seal)
        };
        Locks {
            keys_found: keys().filter(is_cleared).count(),
            keys_needed: keys().count(),
            seals_lit: seals().filter(is_cleared).count(),
            seals_needed: seals().count(),
        }
    }
}

impl Locks {
    /// Whether what holds this exit shut is still missing.
    pub const fn hold(self, exit: RoomKind) -> bool {
        match exit {
            RoomKind::Stairs => self.keys_found < self.keys_needed,
            RoomKind::Gate => self.seals_lit < self.seals_needed,
            _ => false,
        }
    }
}
