//! A floor and its rooms, as they are kept with a drawing and with a climb.
use base_writing::format::number_in_base_36;
use runique::prelude::HashSet;
use serde::{Deserialize, Serialize};

use crate::tower::choices::{
    CaptiveKind, ChestKind, EventChoice, MechanicChoice, Mood, OfferKind, RoomKind, Theme, Trait,
};

/// The weight of a drawing among the variants of its floor.
pub(super) const USUAL_WEIGHT: i32 = 10;

const fn usual_weight() -> i32 {
    USUAL_WEIGHT
}

/// The settings missing from an older climb are the usual ones.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Room {
    pub id: String,
    pub x: i32,
    pub y: i32,
    #[serde(rename = "type")]
    pub kind: RoomKind,
    /// The creature asked for, by its name in the bestiary.
    pub foe: Option<String>,
    pub chest: ChestKind,
    pub heal_percent: i32,
    pub offers: Vec<OfferKind>,
    pub price_percent: i32,
    /// The traits asked for, drawn when there is none.
    pub traits: Vec<Trait>,
    /// The strength of the opponent, against the usual one at this depth.
    pub power_percent: i32,
    /// Whether the reward follows that strength.
    pub power_reward: bool,
    pub waves: i32,
    /// Whether a trial pays like a guardian.
    pub trial_reward: bool,
    /// The steps before the stairs fall.
    pub collapse_steps: i32,
    pub toll_gold: i32,
    pub wander_radius: i32,
    pub captive: CaptiveKind,
    pub mechanic: MechanicChoice,
    pub event: EventChoice,
    #[serde(rename = "key")]
    pub has_key: bool,
}

pub fn room_id(x: i32, y: i32) -> String {
    format!("{x}-{y}")
}

impl Default for Room {
    fn default() -> Self {
        Self::at(0, 0, RoomKind::Empty)
    }
}

impl Room {
    /// A room with the usual settings.
    pub fn at(x: i32, y: i32, kind: RoomKind) -> Self {
        Self {
            id: room_id(x, y),
            x,
            y,
            kind,
            foe: None,
            chest: ChestKind::Both,
            heal_percent: 35,
            offers: OfferKind::ALL.to_vec(),
            price_percent: 100,
            traits: Vec::new(),
            power_percent: 100,
            power_reward: false,
            waves: 3,
            trial_reward: matches!(kind, RoomKind::Trial),
            collapse_steps: 10,
            toll_gold: 60,
            wander_radius: 3,
            captive: CaptiveKind::Random,
            mechanic: MechanicChoice::Random,
            event: EventChoice::Random,
            has_key: false,
        }
    }

    /// The squares the room holds: two by two for a guardian.
    pub fn squares(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (x, y) = (self.x, self.y);
        let held = if self.kind == RoomKind::Boss { 4 } else { 1 };
        let squares = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
        squares.into_iter().take(held)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Floor {
    #[serde(default)]
    pub name: String,
    pub width: i32,
    pub height: i32,
    #[serde(rename = "fog", default)]
    pub has_fog: bool,
    #[serde(rename = "modifier", default = "no_mood")]
    pub mood: Mood,
    #[serde(default = "theme_of_the_height")]
    pub theme: Theme,
    /// A variant of the drawing before it: one of them is drawn at each climb.
    #[serde(rename = "variant", default)]
    pub is_variant: bool,
    #[serde(default = "usual_weight")]
    pub weight: i32,
    pub rooms: Vec<Room>,
}

const fn no_mood() -> Mood {
    Mood::None
}

const fn theme_of_the_height() -> Theme {
    Theme::Auto
}

impl Floor {
    pub(super) fn of_rooms(width: i32, height: i32, rooms: Vec<Room>) -> Self {
        Self {
            name: String::new(),
            width,
            height,
            has_fog: false,
            mood: no_mood(),
            theme: theme_of_the_height(),
            is_variant: false,
            weight: USUAL_WEIGHT,
            rooms,
        }
    }

    /// A corridor, two branches and the great room of a guardian.
    pub fn usual() -> Self {
        use RoomKind::*;
        let mut last = Room::at(7, 4, Chest);
        last.chest = ChestKind::Gear;
        let rooms = [
            (3, 8, Start),
            (3, 7, Monster),
            (3, 6, Monster),
            (3, 5, Campfire),
            (2, 5, Monster),
            (1, 5, Chest),
            (4, 5, Elite),
            (5, 5, Merchant),
            (3, 4, Event),
            (2, 2, Boss),
            (4, 4, Monster),
            (5, 4, Shrine),
            (6, 4, Monster),
        ];
        let rooms = rooms.into_iter().map(|(x, y, kind)| Room::at(x, y, kind));
        Self::of_rooms(9, 9, rooms.chain([last]).collect())
    }

    pub fn room(&self, id: &str) -> Option<&Room> {
        self.rooms.iter().find(|room| room.id == id)
    }

    /// Whether the rooms are hidden until they are near.
    pub fn is_hidden(&self) -> bool {
        self.has_fog || self.mood == Mood::Mist
    }

    /// The rooms seen through the fog: those done, the one of the player, and
    /// those beside them. `None` when nothing is hidden.
    pub fn seen_from<'a>(
        &'a self,
        place: &'a str,
        cleared: &'a [String],
    ) -> Option<HashSet<&'a str>> {
        if !self.is_hidden() {
            return None;
        }
        let squares = self.squares();
        let known = || std::iter::once(place).chain(cleared.iter().map(String::as_str));
        let mut seen: HashSet<&str> = known().collect();
        for id in known() {
            let beside = self.neighbors(id, &squares).into_iter();
            seen.extend(beside.map(|near| near.room.id.as_str()));
        }
        Some(seen)
    }

    /// What the floor looks like at this height.
    pub fn theme_at(&self, floor: i32) -> Theme {
        if self.theme != Theme::Auto {
            return self.theme;
        }
        match floor {
            ..10 => Theme::Stone,
            10..20 => Theme::Moss,
            20..30 => Theme::Crypt,
            30..40 => Theme::Ice,
            40..50 => Theme::Forge,
            50..70 => Theme::Arcane,
            70.. => Theme::Abyss,
        }
    }

    /// The print of the floor: its size, and where each kind of room is. The
    /// climbs keep it, and a floor drawn again starts counting afresh.
    // Bot: `towerLayoutKey` (FNV-1a, in base 36).
    pub fn print(&self) -> String {
        let rooms = self.rooms.iter();
        let mut rooms: Vec<String> = rooms
            .map(|room| format!("{},{}:{}", room.x, room.y, room.kind.name()))
            .collect();
        rooms.sort_unstable();
        let drawn = format!("{}x{}|{}", self.width, self.height, rooms.join(";"));
        let hash = drawn.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        number_in_base_36(u64::from(hash))
    }
}
