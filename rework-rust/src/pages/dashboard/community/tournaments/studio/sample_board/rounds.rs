//! Who meets whom, round by round.
use super::{EMPTY, Slot};
use crate::{
    answer::{Entrant, Layout, LayoutState, Phase, PhaseKind, Stage},
    studio::phases::next_power_of_two,
};
use guild_events::tournament::seeding::seed_order;

/// Each round of lobbies puts players out: there are never that many.
pub(super) const MOST_ROUNDS: i64 = 64;

/// For who goes to the end of the phase.
pub(super) fn rounds_of(kind: PhaseKind, stages: &[Stage]) -> usize {
    let length = |id: &str| {
        let stage = stages.iter().find(|stage| stage.id == id);
        stage.map_or(0, |stage| stage.rounds.len())
    };
    if kind == PhaseKind::Double {
        return length("W").max(length("L")) + length("GF");
    }
    let lengths = stages.iter().map(|stage| stage.rounds.len());
    lengths.max().unwrap_or_default()
}

pub(super) type Rooms = Vec<Vec<Option<Entrant>>>;

/// The matches or the lobbies the staff picked, if they hold every player once.
pub(super) fn picked_by_hand(
    phase: &Phase,
    players: &[Entrant],
    smallest: usize,
) -> (Option<Rooms>, LayoutState) {
    let Some(layout) = &phase.layout else {
        return (None, LayoutState::Auto);
    };
    match rooms_of(layout, players, phase.kind.has_pairs(), smallest) {
        Some(rooms) => (Some(rooms), LayoutState::Manual),
        None => (None, LayoutState::Ignored),
    }
}

fn rooms_of(
    layout: &Layout,
    players: &[Entrant],
    has_pairs: bool,
    smallest: usize,
) -> Option<Rooms> {
    let mut left: Vec<&Entrant> = players
        .iter()
        .filter(|entrant| !entrant.placeholder)
        .collect();
    let mut rooms = Vec::new();
    for room in layout {
        let fits = if has_pairs {
            room.len() == 2 && room.iter().any(Option::is_some)
        } else {
            room.len() >= smallest && room.iter().all(Option::is_some)
        };
        if !fits {
            return None;
        }
        let mut members = Vec::new();
        for id in room {
            members.push(match id {
                None => None,
                Some(id) => {
                    let at = left.iter().position(|entrant| entrant.id == *id)?;
                    Some(left.swap_remove(at).clone())
                }
            });
        }
        rooms.push(members);
    }
    let is_whole = left.is_empty() && players.iter().all(|entrant| !entrant.placeholder);
    is_whole.then_some(rooms)
}

pub(super) fn without_empty_places(rooms: Rooms) -> Vec<Vec<Entrant>> {
    rooms
        .into_iter()
        .map(|room| room.into_iter().flatten().collect())
        .collect()
}

pub(super) fn lobbies_of(
    phase: &Phase,
    players: &[Entrant],
    picked: Option<Rooms>,
) -> Vec<Vec<Entrant>> {
    picked
        .map(without_empty_places)
        .unwrap_or_else(|| split(players, phase.lobby_size))
}

pub(super) fn split(players: &[Entrant], lobby_size: i64) -> Vec<Vec<Entrant>> {
    shared_out(players, players.len().div_ceil(lobby_size as usize))
}

/// There and back (A B C C B A…), so that the levels are even.
pub(super) fn shared_out(players: &[Entrant], count: usize) -> Vec<Vec<Entrant>> {
    let mut rooms = vec![Vec::new(); count];
    for (at, player) in players.iter().enumerate() {
        let (lap, index) = (at / count, at % count);
        let index = if lap % 2 == 1 {
            count - 1 - index
        } else {
            index
        };
        rooms[index].push(player.clone());
    }
    rooms
}

/// The first round of a bracket: a power of two of places.
pub(super) fn first_slots(players: &[Entrant], picked: Option<Rooms>) -> Vec<Slot> {
    let slot = |entrant: Option<&Entrant>| entrant.map_or(EMPTY, Slot::of);
    let mut slots: Vec<Slot> = match &picked {
        Some(rooms) => rooms
            .iter()
            .flatten()
            .map(|entrant| slot(entrant.as_ref()))
            .collect(),
        None => seed_order(next_power_of_two(players.len() as i64) as usize)
            .into_iter()
            .map(|seed| slot(players.get(seed - 1)))
            .collect(),
    };
    let size = next_power_of_two(slots.len() as i64) as usize;
    slots.resize(size, EMPTY);
    slots
}

pub(super) fn in_pairs(slots: &[Slot]) -> Vec<(Slot, Slot)> {
    slots
        .chunks_exact(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect()
}

/// Every meeting of a group, day by day: the first one stays, the others turn.
pub(super) fn everyone_meets(count: usize) -> Vec<Vec<(usize, usize)>> {
    let mut seats: Vec<Option<usize>> = (0..count).map(Some).collect();
    if count % 2 == 1 {
        seats.push(None);
    }
    let mut days = Vec::new();
    for _ in 1..seats.len() {
        let half = seats.len() / 2;
        let pairs = (0..half).filter_map(|at| Some((seats[at]?, seats[seats.len() - 1 - at]?)));
        days.push(pairs.collect());
        seats[1..].rotate_right(1);
    }
    days
}
