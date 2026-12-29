//! How often each room, exit and mood is drawn, and how many of them fit.
use crate::tower::choices::{Mood, RoomKind};

type Weights<const N: usize> = [(RoomKind, f64); N];

pub(super) const PATH: Weights<5> = [
    (RoomKind::Monster, 64.0),
    (RoomKind::Empty, 17.0),
    (RoomKind::Elite, 8.0),
    (RoomKind::Event, 6.0),
    (RoomKind::Trap, 5.0),
];

pub(super) const BRANCH: Weights<2> = [(RoomKind::Monster, 75.0), (RoomKind::Empty, 25.0)];

pub(super) const BRANCH_END: Weights<13> = [
    (RoomKind::Monster, 28.0),
    (RoomKind::Elite, 23.0),
    (RoomKind::Event, 14.0),
    (RoomKind::Chest, 12.0),
    (RoomKind::Merchant, 8.0),
    (RoomKind::Mercenary, 6.0),
    (RoomKind::Trial, 5.0),
    (RoomKind::Campfire, 5.0),
    (RoomKind::Shrine, 4.0),
    (RoomKind::Mentor, 4.0),
    (RoomKind::Fountain, 3.0),
    (RoomKind::Prisoner, 4.0),
    (RoomKind::Oracle, 3.0),
];

pub(super) const EXITS: Weights<6> = [
    (RoomKind::Boss, 50.0),
    (RoomKind::Stairs, 15.0),
    (RoomKind::Gate, 15.0),
    (RoomKind::Exit, 8.0),
    (RoomKind::Collapse, 7.0),
    (RoomKind::Toll, 5.0),
];

pub(super) const MOODS: [(Mood, f64); 7] = [
    (Mood::None, 64.0),
    (Mood::Flooded, 7.0),
    (Mood::Burning, 7.0),
    (Mood::Blessed, 7.0),
    (Mood::Mist, 5.0),
    (Mood::Frost, 5.0),
    (Mood::Moonless, 5.0),
];

/// The rooms of each kind at most: rewards would rain without it.
pub(super) const fn most_of(kind: RoomKind) -> Option<u32> {
    use RoomKind::*;
    match kind {
        Shrine | Merchant | Mercenary | Campfire | Trial | Mentor | Fountain | Prisoner
        | Oracle => Some(1),
        Chest | Event | Elite | Trap => Some(2),
        _ => None,
    }
}

/// What comes instead of one room too many, else what the caller asks for.
pub(super) const fn instead_of(kind: RoomKind) -> Option<RoomKind> {
    use RoomKind::*;
    match kind {
        Elite | Event | Trap | Trial => Some(Monster),
        _ => None,
    }
}
