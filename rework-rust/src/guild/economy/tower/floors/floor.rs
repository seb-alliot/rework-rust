//! A floor and its rooms, checked as the bot does.
use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::drawing_rules::{
    CAPTIVES, CHESTS, ENTRANCES, ENTRIES, EVENTS, EXITS, LONGEST_FOE, LONGEST_NAME, MECHANICS,
    MODIFIERS, MOST_OFFERS, MOST_ROOMS, MOST_TRAITS, ROOMS, SIDE, THEMES, TRAITS, USUAL_WEIGHT,
    WEIGHT, WELLS, WITH_FOE, WITH_KEY, chosen,
};
use crate::formulaires::towers::tower_settings::OFFERS;
use base::common::web::sent_values::{clamped, cut_text, length, number, text};

/// Why a floor is refused, for whoever draws it.
pub(super) type Why = String;

fn reason_text(key: &str) -> Why {
    t(key).into_owned()
}

pub(super) struct Room {
    x: i32,
    y: i32,
    kind: &'static str,
    has_key: bool,
    shown: Value,
}

impl Room {
    pub(super) fn of(sent: &Value) -> Result<Self, Why> {
        if !sent.is_object() {
            return Err(reason_text("api.tower_room_invalid"));
        }
        let kind = sent.get("type").and_then(Value::as_str);
        let Some(kind) = ROOMS.into_iter().find(|known| Some(*known) == kind) else {
            return Err(reason_text("api.tower_room_unknown"));
        };
        let place = |key: &str| {
            let at = number(sent.get(key))?;
            // Far out of any floor is as wrong as between two squares.
            (at.fract() == 0.0 && at.abs() <= 1000.0).then_some(at as i32)
        };
        let (Some(x), Some(y)) = (place("x"), place("y")) else {
            return Err(reason_text("api.tower_room_place_invalid"));
        };

        let has_foe = WITH_FOE.contains(&kind);
        let is_trial = kind == "TRIAL";
        let has_power = has_foe || is_trial || kind == "AMBUSH";
        let is_on = |key: &str| sent.get(key) == Some(&Value::Bool(true));
        let has_key = WITH_KEY.contains(&kind) && is_on("key");
        let whole = |key: &str, limits, usual| clamped(sent.get(key), limits, usual);
        let listed = |key: &str| sent.get(key).and_then(Value::as_array);

        let foe = cut_text(text(sent.get("foe")), LONGEST_FOE);
        let offers: Vec<&str> = match listed("offers") {
            Some(sent) => sent
                .iter()
                .filter_map(Value::as_str)
                .filter(|offer| OFFERS.contains(offer))
                .take(MOST_OFFERS)
                .collect(),
            None => OFFERS.to_vec(),
        };
        if kind == "MERCHANT" && offers.is_empty() {
            return Err(reason_text("api.tower_merchant_empty"));
        }
        let mut traits: Vec<&str> = Vec::new();
        if has_foe || kind == "AMBUSH" {
            let sent = listed("traits").into_iter().flatten();
            for name in sent.filter_map(Value::as_str) {
                if TRAITS.contains(&name) && !traits.contains(&name) && traits.len() < MOST_TRAITS {
                    traits.push(name);
                }
            }
        }
        let shown = json!({
            "id": format!("{x}-{y}"),
            "x": x,
            "y": y,
            "type": kind,
            "foe": (has_foe && !foe.is_empty()).then_some(foe),
            "chest": chosen(sent.get("chest"), &CHESTS),
            "healPercent": whole("healPercent", 5..=100, 35),
            "offers": offers,
            "pricePercent": whole("pricePercent", 10..=500, 100),
            "traits": traits,
            "powerPercent": if has_power { whole("powerPercent", 50..=300, 100) } else { 100 },
            "powerReward": has_power && is_on("powerReward"),
            "waves": if is_trial { whole("waves", 2..=5, 3) } else { 3 },
            "trialReward": is_trial && sent.get("trialReward") != Some(&Value::Bool(false)),
            "collapseSteps": whole("collapseSteps", 3..=40, 10),
            "tollGold": whole("tollGold", 1..=10_000, 60),
            "wanderRadius": whole("wanderRadius", 1..=6, 3),
            "captive": chosen(sent.get("captive"), &CAPTIVES),
            "mechanic": chosen(sent.get("mechanic"), &MECHANICS),
            "event": chosen(sent.get("event"), &EVENTS),
            "key": has_key,
        });
        Ok(Self {
            x,
            y,
            kind,
            has_key,
            shown,
        })
    }

    /// The squares the room holds.
    fn squares(&self) -> Vec<(i32, i32)> {
        let (x, y) = (self.x, self.y);
        if self.kind == "BOSS" {
            vec![(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
        } else {
            vec![(x, y)]
        }
    }
}

/// A drawn floor, or a variant of the one before it: one of them is drawn at
/// each climb, by its weight.
pub(crate) struct Floor {
    pub(crate) name: String,
    width: i32,
    height: i32,
    has_fog: bool,
    modifier: &'static str,
    theme: &'static str,
    pub(super) is_variant: bool,
    pub(super) weight: i32,
    pub(super) rooms: Vec<Room>,
}

#[derive(Serialize)]
pub struct ShownFloorPlan<'a> {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub fog: bool,
    pub modifier: String,
    pub theme: String,
    pub variant: bool,
    pub weight: i32,
    pub rooms: Vec<&'a Value>,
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

    pub(super) fn shown(&self) -> ShownFloorPlan<'_> {
        let rooms: Vec<&Value> = self.rooms.iter().map(|room| &room.shown).collect();
        ShownFloorPlan {
            name: self.name.clone(),
            width: self.width,
            height: self.height,
            fog: self.has_fog,
            modifier: self.modifier.to_string(),
            theme: self.theme.to_string(),
            variant: self.is_variant,
            weight: self.weight,
            rooms: rooms.clone(),
        }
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

/// Refuses a floor without one kind of entry, one way out, and what opens it.
fn check_ways(rooms: &[Room]) -> Result<(), Why> {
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
fn reached(rooms: &[Room], squares: &HashMap<(i32, i32), usize>) -> usize {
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
