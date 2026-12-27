//! A floor and its rooms, checked as the bot does.
use runique::prelude::Serialize;
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use super::{
    Why,
    drawing_rules::{
        LONGEST_NAME, MODIFIERS, MOST_ROOMS, SIDE, THEMES, USUAL_WEIGHT, WEIGHT, chosen,
    },
    reason_text,
    room::Room,
    ways::{check_ways, reached},
};
use base_writing::sent_values::{clamped, length, text};

/// A drawn floor, or a variant of the one before it: one of them is drawn at
/// each climb, by its weight.
#[derive(Serialize)]
pub struct Floor {
    pub(crate) name: String,
    width: i32,
    height: i32,
    #[serde(rename = "fog")]
    has_fog: bool,
    modifier: &'static str,
    theme: &'static str,
    #[serde(rename = "variant")]
    pub(super) is_variant: bool,
    pub(super) weight: i32,
    pub(super) rooms: Vec<Room>,
}

impl Floor {
    pub(super) fn of(sent: &Value) -> Result<Self, Why> {
        if !sent.is_object() {
            return Err(reason_text("api.tower_floor_invalid"));
        }
        let side = |key: &str| clamped(sent.get(key), SIDE, 0);
        let (width, height) = (side("width"), side("height"));
        if width == 0 || height == 0 {
            return Err(tf("api.tower_floor_size", &[*SIDE.start(), *SIDE.end()]));
        }
        let Some(rooms) = sent.get("rooms").and_then(Value::as_array) else {
            return Err(reason_text("api.tower_rooms_invalid"));
        };
        if rooms.len() > MOST_ROOMS {
            return Err(tf("api.tower_too_many_rooms", &[MOST_ROOMS]));
        }
        let rooms: Vec<Room> = rooms.iter().map(Room::of).collect::<Result<_, _>>()?;
        let mut squares: HashMap<(i32, i32), usize> = HashMap::new();
        for (index, room) in rooms.iter().enumerate() {
            for (x, y) in room.squares() {
                if !(0..width).contains(&x) || !(0..height).contains(&y) {
                    return Err(reason_text(if room.kind == "BOSS" {
                        "api.tower_boss_outside"
                    } else {
                        "api.tower_room_outside"
                    }));
                }
                if squares.insert((x, y), index).is_some() {
                    return Err(reason_text("api.tower_rooms_overlap"));
                }
            }
        }
        check_ways(&rooms)?;
        let name = text(sent.get("name"));
        if length(name) > LONGEST_NAME {
            return Err(tf("api.tower_floor_name_too_long", &[LONGEST_NAME]));
        }
        let apart = rooms.len() - reached(&rooms, &squares);
        if apart > 0 {
            return Err(tf("api.tower_rooms_apart", &[apart]));
        }
        let is_on = |key: &str| sent.get(key) == Some(&Value::Bool(true));
        Ok(Self {
            name: name.to_string(),
            width,
            height,
            has_fog: is_on("fog"),
            modifier: chosen(sent.get("modifier"), &MODIFIERS),
            theme: chosen(sent.get("theme"), &THEMES),
            is_variant: is_on("variant"),
            weight: clamped(sent.get("weight"), WEIGHT, USUAL_WEIGHT),
            rooms,
        })
    }

    /// The print of the floor: its size, and where each kind of room is. The
    /// games keep it, and a floor drawn again starts counting afresh.
    // Bot: `towerLayoutKey` (FNV-1a, in base 36).
    pub(crate) fn print(&self) -> String {
        let mut rooms: Vec<String> = self
            .rooms
            .iter()
            .map(|room| format!("{},{}:{}", room.x, room.y, room.kind))
            .collect();
        rooms.sort_unstable();
        let drawn = format!("{}x{}|{}", self.width, self.height, rooms.join(";"));
        let hash = drawn.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        in_base_36(hash)
    }
}

fn in_base_36(mut number: u32) -> String {
    let mut digits = Vec::new();
    loop {
        digits.extend(char::from_digit(number % 36, 36));
        number /= 36;
        if number == 0 {
            return digits.iter().rev().collect();
        }
    }
}
