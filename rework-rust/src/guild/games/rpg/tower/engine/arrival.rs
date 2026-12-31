//! Reaching a floor: where the player lands, and what each room hides, drawn
//! at once so that they see it before going in.
use super::{
    opponents::drawn_traits,
    state::{ClimbState, Door, Move, Place, RoomInfo, Wanderer},
};
use crate::{
    chance::SeededRng,
    tower::{
        choices::{EventId, FoeRank, Mechanic, MechanicChoice, Mood, RoomKind},
        map::{Floor, Room},
    },
};

/// A fire starts at least this far from the entry, to let the player leave.
const FIRE_DISTANCE: i32 = 3;

/// The rank of who holds a room.
const fn rank_in(kind: RoomKind) -> Option<FoeRank> {
    use RoomKind::*;
    match kind {
        Monster | Ambush => Some(FoeRank::Combat),
        Elite | Seal | Mimic | Wanderer | Prisoner => Some(FoeRank::Elite),
        Boss | Collapse => Some(FoeRank::Boss),
        _ => None,
    }
}

fn mechanic_of(choice: MechanicChoice, luck: &mut SeededRng) -> Option<Mechanic> {
    match choice {
        MechanicChoice::None => None,
        MechanicChoice::Random => Some(luck.one_of(Mechanic::ALL)),
        MechanicChoice::Shield => Some(Mechanic::Shield),
        MechanicChoice::Summoner => Some(Mechanic::Summoner),
        MechanicChoice::Phases => Some(Mechanic::Phases),
    }
}

impl Place {
    /// The first floor of a climb, `None` when it can't be entered.
    pub(super) fn first(floor: Floor, luck: &mut SeededRng) -> Option<Self> {
        let start = floor.start()?.id.clone();
        let mut place = Self {
            layout: floor,
            depth: Some(1),
            floor_base: Some(1),
            floor_start: Some(1),
            cleared: vec![start.clone()],
            pos: start,
            prev: None,
            rooms: std::collections::BTreeMap::new(),
            ghosts: Vec::new(),
            steps: 0,
            entry_choices: Vec::new(),
            wanderers: Vec::new(),
            is_revealed: false,
            oracle_path: None,
            conquered: Vec::new(),
            fire: None,
            mist_lifted: false,
        };
        place.land(luck);
        Some(place)
    }

    /// Lands at the start, in one of the wells, or before the entrances to
    /// choose from.
    pub(super) fn land(&mut self, luck: &mut SeededRng) {
        self.steps = 0;
        let of_kind = |kind: RoomKind| {
            let rooms = self.layout.entries().filter(move |room| room.kind == kind);
            rooms.map(|room| room.id.clone()).collect::<Vec<_>>()
        };
        let entrances = of_kind(RoomKind::Entrance);
        if let Some(first) = entrances.first() {
            self.pos = first.clone();
            self.cleared = Vec::new();
            self.entry_choices = entrances;
            return;
        }
        let start = of_kind(RoomKind::Start).into_iter().next();
        let wells = of_kind(RoomKind::Well);
        let Some(landed) = start.or_else(|| luck.pick(&wells).cloned()) else {
            return;
        };
        self.cleared = vec![landed.clone()];
        self.pos = landed;
        self.entry_choices = Vec::new();
    }

    /// Draws what each room of the floor hides.
    pub(super) fn prepare(&mut self, luck: &mut SeededRng) {
        let level = self.level(1);
        self.rooms.clear();
        for room in &self.layout.rooms {
            let info = if let Some(rank) = rank_in(room.kind) {
                RoomInfo {
                    traits: if room.traits.is_empty() {
                        drawn_traits(rank, level, luck)
                    } else {
                        room.traits.clone()
                    },
                    mechanic: if rank == FoeRank::Boss {
                        mechanic_of(room.mechanic, luck)
                    } else {
                        None
                    },
                    event: None,
                }
            } else if room.kind == RoomKind::Event {
                let event = room.event.imposed();
                RoomInfo {
                    event: Some(event.unwrap_or_else(|| luck.one_of(EventId::ALL))),
                    ..RoomInfo::default()
                }
            } else {
                continue;
            };
            self.rooms.insert(room.id.clone(), info);
        }
        let lairs = self.layout.rooms.iter();
        let lairs = lairs.filter(|room| room.kind == RoomKind::Wanderer);
        self.wanderers = lairs
            .map(|room| Wanderer {
                lair: room.id.clone(),
                pos: room.id.clone(),
                radius: room.wander_radius,
            })
            .collect();
        self.is_revealed = false;
        self.oracle_path = None;
        self.mist_lifted = false;
        self.fire = (self.layout.mood == Mood::Burning).then(|| self.first_fire(luck));
    }

    fn first_fire(&self, luck: &mut SeededRng) -> Vec<String> {
        let distances = self.layout.distances();
        let inside = || {
            let rooms = self.layout.rooms.iter();
            rooms.filter(|room| !room.kind.is_entry())
        };
        let is_far = |room: &&Room| {
            let distance = distances.get(room.id.as_str());
            distance.is_some_and(|distance| *distance >= FIRE_DISTANCE)
        };
        let mut rooms: Vec<&Room> = inside().filter(is_far).collect();
        if rooms.is_empty() {
            rooms = inside().collect();
        }
        if rooms.is_empty() {
            return Vec::new();
        }
        let first = luck.pick(&rooms);
        first.map(|room| room.id.clone()).into_iter().collect()
    }

    /// The rooms the player may go to.
    pub(super) fn moves(&self) -> Vec<Move> {
        let near = self.layout.neighbors(&self.pos, &self.layout.squares());
        near.into_iter()
            .map(|near| Move {
                room_id: near.room.id.clone(),
                kind: near.room.kind,
                direction: near.direction,
                is_cleared: self.cleared.contains(&near.room.id),
            })
            .collect()
    }
}

const DOORS: [(Door, f64); 6] = [
    (Door::Combat, 45.0),
    (Door::Elite, 18.0),
    (Door::Treasure, 12.0),
    (Door::Campfire, 13.0),
    (Door::Merchant, 12.0),
    (Door::Event, 10.0),
];

/// Three different doors, or the guardian alone. The first floor always has a
/// fight, so that the first choice isn't a free chest.
fn drawn_doors(floor: i32, is_guarded: bool, luck: &mut SeededRng) -> Vec<Door> {
    if is_guarded {
        return vec![Door::Boss];
    }
    let mut left = DOORS.to_vec();
    let mut doors = Vec::with_capacity(3);
    if floor == 1 {
        doors.push(Door::Combat);
        left.retain(|(door, _)| *door != Door::Combat);
    }
    while doors.len() < 3
        && let Some(door) = luck.weighted(&left)
    {
        doors.push(door);
        left.retain(|(other, _)| *other != door);
    }
    doors
}

impl ClimbState {
    /// The doors of a floor without any map, and what stands behind them.
    pub(super) fn set_doors(&mut self, floor: i32, boss_every: i32, luck: &mut SeededRng) {
        let is_guarded = floor.checked_rem(boss_every) == Some(0);
        self.doors = drawn_doors(floor, is_guarded, luck);
        let mut behind = Vec::with_capacity(self.doors.len());
        for door in &self.doors {
            let rank = match door {
                Door::Combat => Some(FoeRank::Combat),
                Door::Elite => Some(FoeRank::Elite),
                Door::Boss => Some(FoeRank::Boss),
                _ => None,
            };
            let mut info = RoomInfo::default();
            if let Some(rank) = rank {
                info.traits = drawn_traits(rank, floor, luck);
                if rank == FoeRank::Boss {
                    info.mechanic = Some(luck.one_of(Mechanic::ALL));
                }
            } else if *door == Door::Event {
                info.event = Some(luck.one_of(EventId::ALL));
            }
            behind.push(info);
        }
        self.door_info = behind;
    }
}
