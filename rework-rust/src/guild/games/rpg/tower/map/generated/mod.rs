//! The floors generated above the drawn ones (`rpgTowerGen.ts`): the entry at
//! the bottom, the exit at the top, a winding path between them and some short
//! branches. Everything comes from a number: the climbers of a same day all
//! see the same floors.
mod exits;
mod tables;

use runique::prelude::HashMap;

use super::floor::{Floor, Room};
use crate::{
    chance::{SeededRng, js_numbers::floor_i32},
    tower::choices::{Mood, RoomKind},
};
use tables::{BRANCH, BRANCH_END, EXITS, MOODS, PATH, instead_of, most_of};

const WIDTH: i32 = 7;
const HEIGHT: i32 = 9;
/// The row under the guardian, who holds the two rows above.
const GUARD_ROW: i32 = 2;

const MIMIC_CHANCE: f64 = 0.25;
const AMBUSH_CHANCE: f64 = 0.15;
const WANDERER_CHANCE: f64 = 0.25;
const PORTAL_CHANCE: f64 = 0.2;

/// From this height an elite may be a champion, more and more often.
const CHAMPION_FLOOR: i32 = 6;
const CHAMPION_CHANCE: f64 = 0.03;
const MOST_CHAMPION_CHANCE: f64 = 0.35;
const STRONG_CHAMPION_FLOOR: i32 = 20;

/// The number of a floor, from the one of the climb and the height.
pub fn floor_seed(seed: i32, floor: i32) -> i32 {
    let mixed = (seed ^ 0x9e37_79b9_u32.cast_signed()).wrapping_mul(0x85eb_ca6b_u32.cast_signed());
    mixed.wrapping_add(floor.wrapping_mul(0xc2b2_ae35_u32.cast_signed()))
}

/// A floor being built. The rooms keep the order they were first placed in,
/// which every draw among them depends on.
struct Building {
    luck: SeededRng,
    rooms: Vec<Room>,
    used: HashMap<RoomKind, u32>,
    exit: RoomKind,
    guardian_x: i32,
    path: Vec<(i32, i32)>,
}

impl Building {
    fn at(&mut self, x: i32, y: i32) -> Option<&mut Room> {
        self.rooms
            .iter_mut()
            .find(|room| (room.x, room.y) == (x, y))
    }

    /// Puts a room, in place of the one already there.
    fn put(&mut self, room: Room) {
        match self.at(room.x, room.y) {
            Some(there) => *there = room,
            None => self.rooms.push(room),
        }
    }

    /// Puts a room where there is none.
    fn put_if_free(&mut self, x: i32, y: i32, kind: RoomKind) {
        if self.at(x, y).is_none() {
            self.rooms.push(Room::at(x, y, kind));
        }
    }

    fn draw(&mut self, weights: &[(RoomKind, f64)]) -> RoomKind {
        self.luck.weighted(weights).unwrap_or(RoomKind::Monster)
    }

    /// The kind drawn, or a plain room once there are enough of it.
    fn limited(&mut self, kind: RoomKind, otherwise: RoomKind) -> RoomKind {
        let Some(most) = most_of(kind) else {
            return kind;
        };
        let used = self.used.entry(kind).or_default();
        if *used >= most {
            return instead_of(kind).unwrap_or(otherwise);
        }
        *used += 1;
        kind
    }

    /// One more room of the main path. Its kind is drawn even where a room
    /// already stands, as the bot does.
    fn walk_to(&mut self, x: i32, y: i32) {
        self.path.push((x, y));
        let drawn = self.draw(&PATH);
        let kind = self.limited(drawn, RoomKind::Monster);
        self.put_if_free(x, y, kind);
    }

    /// Whether the guardian holds this square.
    fn is_guarded(&self, x: i32, y: i32) -> bool {
        let holds = (self.guardian_x..=self.guardian_x + 1).contains(&x);
        self.exit == RoomKind::Boss && y < GUARD_ROW && holds
    }

    /// Drifts by some rooms on each row, then climbs, up to a square under the
    /// guardian. Gives where it ends.
    fn main_path(&mut self, end_x: i32) -> (i32, i32) {
        let (mut x, mut y) = (WIDTH / 2, HEIGHT - 1);
        self.path.push((x, y));
        self.put_if_free(x, y, RoomKind::Start);
        while y > GUARD_ROW {
            let toward = (end_x - x).signum();
            let goes_there = self.luck.happens(0.6) && toward != 0;
            let side = if goes_there {
                toward
            } else if self.luck.happens(0.5) {
                -1
            } else {
                1
            };
            for _ in 0..self.luck.below(3) {
                if !(0..WIDTH).contains(&(x + side)) {
                    break;
                }
                x += side;
                self.walk_to(x, y);
            }
            y -= 1;
            self.walk_to(x, y);
        }
        while x != end_x {
            x += (end_x - x).signum();
            self.walk_to(x, y);
        }
        (x, y)
    }

    /// Short dead ends that lead to a reward.
    fn branches(&mut self) {
        for _ in 0..2 + self.luck.below(3) {
            let from = 1 + self.luck.below(self.path.len() - 1);
            let (mut x, mut y) = self.path[from];
            let (right, down) = self.luck.one_of([(1, 0), (-1, 0), (0, -1), (0, 1)]);
            let length = 1 + self.luck.below(2);
            let mut carved = Vec::new();
            for _ in 0..length {
                let (next_x, next_y) = (x + right, y + down);
                let is_inside = (0..WIDTH).contains(&next_x) && (0..HEIGHT).contains(&next_y);
                if !is_inside
                    || self.is_guarded(next_x, next_y)
                    || self.at(next_x, next_y).is_some()
                {
                    break;
                }
                (x, y) = (next_x, next_y);
                carved.push((x, y));
            }
            let end = carved.len();
            for (place, (x, y)) in (1..).zip(carved) {
                let kind = if place == end {
                    let drawn = self.draw(&BRANCH_END);
                    self.limited(drawn, RoomKind::Empty)
                } else {
                    self.draw(&BRANCH)
                };
                self.put_if_free(x, y, kind);
            }
        }
    }

    /// Some chests bite, and some corridors hide an ambush.
    fn hide_traps(&mut self) {
        for room in &mut self.rooms {
            let hidden = match room.kind {
                RoomKind::Chest if self.luck.happens(MIMIC_CHANCE) => RoomKind::Mimic,
                RoomKind::Empty if self.luck.happens(AMBUSH_CHANCE) => RoomKind::Ambush,
                _ => continue,
            };
            *room = Room::at(room.x, room.y, hidden);
        }
    }

    /// The places of the rooms `wanted` accepts.
    fn places(&self, wanted: impl Fn(&Room) -> bool) -> Vec<(i32, i32)> {
        let rooms = self.rooms.iter().filter(|room| wanted(room));
        rooms.map(|room| (room.x, room.y)).collect()
    }

    fn add_wanderer(&mut self) {
        if !self.luck.happens(WANDERER_CHANCE) {
            return;
        }
        let corridors = self.places(|room| room.kind == RoomKind::Empty);
        if corridors.is_empty() {
            return;
        }
        if let Some((x, y)) = self.luck.pick(&corridors) {
            self.put(Room::at(*x, *y, RoomKind::Wanderer));
        }
    }

    /// Two portals sometimes link the bottom and the top: a short cut to find.
    fn add_portals(&mut self) {
        if !self.luck.happens(PORTAL_CHANCE) {
            return;
        }
        let is_plain = |room: &Room| matches!(room.kind, RoomKind::Monster | RoomKind::Empty);
        let low = self.places(|room| is_plain(room) && room.y >= HEIGHT - 3);
        let high = self.places(|room| is_plain(room) && room.y <= GUARD_ROW + 1);
        if low.is_empty() || high.is_empty() {
            return;
        }
        let ends = (self.luck.pick(&low), self.luck.pick(&high));
        if let (Some(&(low_x, low_y)), Some(&(high_x, high_y))) = ends {
            self.put(Room::at(low_x, low_y, RoomKind::WarpA));
            self.put(Room::at(high_x, high_y, RoomKind::WarpB));
        }
    }
}

/// Drawn apart: the champions don't change the shape of a floor.
fn add_champions(rooms: &mut [Room], seed: i32, floor: i32) {
    if floor < CHAMPION_FLOOR {
        return;
    }
    let mut luck = SeededRng::new(seed ^ 0x5bd1_e995);
    let height = f64::from(floor - CHAMPION_FLOOR + 1);
    let chance = MOST_CHAMPION_CHANCE.min(height * CHAMPION_CHANCE);
    let is_strong = floor >= STRONG_CHAMPION_FLOOR;
    for room in rooms.iter_mut().filter(|room| room.kind == RoomKind::Elite) {
        if luck.happens(chance) {
            room.power_percent = if is_strong { 150 } else { 125 };
            room.power_reward = true;
        }
    }
}

/// The floor a number gives at this height.
pub(super) fn generate(seed: i32, has_fog: bool, floor: i32) -> Floor {
    let mut luck = SeededRng::new(seed);
    let exit = luck.weighted(&EXITS).unwrap_or(RoomKind::Boss);
    let mood = luck.weighted(&MOODS).unwrap_or(Mood::None);
    let guardian_x = 1 + floor_i32(luck.draw() * f64::from(WIDTH - 3));
    let mut building = Building {
        luck,
        rooms: Vec::new(),
        used: HashMap::new(),
        exit,
        guardian_x,
        path: Vec::new(),
    };
    let end_x = guardian_x + i32::from(building.luck.below(2) == 1);
    let end = building.main_path(end_x);
    building.close(end, floor);
    building.branches();
    building.hide_traps();
    building.lock_exit();
    building.add_wanderer();
    building.add_portals();
    add_champions(&mut building.rooms, seed, floor);
    if exit == RoomKind::Boss {
        building.rooms.push(Room::at(guardian_x, 0, RoomKind::Boss));
    }
    let floor = Floor {
        mood,
        ..Floor::of_rooms(WIDTH, HEIGHT, building.rooms)
    };
    // The rooms are linked by the way they are placed: this is a safeguard.
    let floor = if exits::can_be_left(&floor) {
        floor
    } else {
        Floor::usual()
    };
    Floor { has_fog, ..floor }
}
