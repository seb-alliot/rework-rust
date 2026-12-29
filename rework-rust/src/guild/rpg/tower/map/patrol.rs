//! Where a wandering monster goes: it never takes anyone's reward nor blocks
//! the only way.
use std::collections::VecDeque;

use runique::prelude::HashMap;

use super::{
    floor::{Floor, Room},
    ways::{Direction, Squares},
};
use crate::tower::choices::RoomKind;

/// Whether it may go in: the corridors, and the fights already won.
pub fn may_wander_into(room: &Room, cleared: &[String]) -> bool {
    use RoomKind::*;
    match room.kind {
        Empty | Wanderer => true,
        Monster | Elite | Ambush | Trap => cleared.contains(&room.id),
        _ => false,
    }
}

/// The rooms at `radius` of its lair at most, without the portals.
pub fn wander_zone<'a>(
    floor: &'a Floor,
    squares: &Squares<'a>,
    lair: &'a str,
    radius: i32,
) -> HashMap<&'a str, i32> {
    let mut distances = HashMap::from([(lair, 0)]);
    let mut to_visit = VecDeque::from([(lair, 0)]);
    while let Some((id, distance)) = to_visit.pop_front() {
        if distance >= radius {
            continue;
        }
        for near in floor.neighbors(id, squares) {
            let id = near.room.id.as_str();
            if near.direction != Direction::Warp && !distances.contains_key(id) {
                distances.insert(id, distance + 1);
                to_visit.push_back((id, distance + 1));
            }
        }
    }
    distances
}
