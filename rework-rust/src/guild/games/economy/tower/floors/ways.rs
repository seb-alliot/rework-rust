//! The ways of a floor: how it is entered, crossed and left.
use runique::{prelude::*, translation::tf};

use super::{
    Why,
    drawing_rules::{ENTRANCES, ENTRIES, EXITS, WELLS},
    reason_text,
    room::Room,
};

/// Refuses a floor without one kind of entry, one way out, and what opens it.
pub(super) fn check_ways(rooms: &[Room]) -> Result<(), Why> {
    let count = |kind: &str| rooms.iter().filter(|room| room.kind == kind).count();
    let entries = ENTRIES.map(count);
    let [starts, wells, entrances] = entries;
    if entries.iter().filter(|count| **count > 0).count() != 1 {
        return Err(reason_text("api.tower_entries_mixed"));
    }
    if starts > 1 {
        return Err(reason_text("api.tower_too_many_starts"));
    }
    if wells > 0 && !WELLS.contains(&wells) {
        return Err(tf("api.tower_wells_count", &[*WELLS.start(), *WELLS.end()]));
    }
    if entrances > 0 && !ENTRANCES.contains(&entrances) {
        let limits = [*ENTRANCES.start(), *ENTRANCES.end()];
        return Err(tf("api.tower_entrances_count", &limits));
    }

    let mut exits = rooms.iter().filter(|room| EXITS.contains(&room.kind));
    let Some(exit) = exits.next() else {
        return Err(reason_text("api.tower_exit_missing"));
    };
    if exits.next().is_some() {
        return Err(reason_text("api.tower_too_many_exits"));
    }
    let (portals, twins) = (count("WARP_A"), count("WARP_B"));
    if portals > 1 || twins > 1 {
        return Err(reason_text("api.tower_too_many_portals"));
    }
    if portals != twins {
        return Err(reason_text("api.tower_portal_alone"));
    }
    let has_keys = rooms.iter().any(|room| room.has_key);
    let has_seals = count("SEAL") > 0;
    match (exit.kind, has_keys, has_seals) {
        ("STAIRS", false, _) => Err(reason_text("api.tower_keys_missing")),
        (kind, true, _) if kind != "STAIRS" => Err(reason_text("api.tower_keys_useless")),
        ("GATE", _, false) => Err(reason_text("api.tower_seals_missing")),
        (kind, _, true) if kind != "GATE" => Err(reason_text("api.tower_seals_useless")),
        _ => Ok(()),
    }
}

/// How many rooms can be reached from the entries, by the sides and by the
/// portals.
pub(super) fn reached(rooms: &[Room], squares: &HashMap<(i32, i32), usize>) -> usize {
    let twin_of = |room: &Room| {
        let twin = match room.kind {
            "WARP_A" => "WARP_B",
            "WARP_B" => "WARP_A",
            _ => return None,
        };
        rooms.iter().position(|room| room.kind == twin)
    };
    let mut to_visit: Vec<usize> = (0..rooms.len())
        .filter(|index| ENTRIES.contains(&rooms[*index].kind))
        .collect();
    let mut reached: HashSet<usize> = to_visit.iter().copied().collect();
    while let Some(index) = to_visit.pop() {
        let room = &rooms[index];
        let mut beside: Vec<usize> = Vec::new();
        for (x, y) in room.squares() {
            let around = [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)];
            beside.extend(around.iter().filter_map(|square| squares.get(square)));
        }
        for next in beside.into_iter().chain(twin_of(room)) {
            if reached.insert(next) {
                to_visit.push(next);
            }
        }
    }
    reached.len()
}
