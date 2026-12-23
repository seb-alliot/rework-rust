//! The floors drawn for the Tower, read again as the bot reads them
//! (`rpgTowerMap.ts`): one that no longer passes the checks is left out
//! instead of closing the whole tower.
//!
//! A floor is a grid of rooms, two rooms touching by a side being linked. The
//! guardian holds a room of two by two, from its top left corner.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use runique::translation::{t, tf};

use crate::common::sent_values::{clamped, cut, length, number, text};

/// The sides of a floor, from the smallest to the largest.
pub(super) const SIDE: RangeInclusive<i32> = 3..=20;
pub(super) const MOST_ROOMS: usize = 300;
/// The drawn floors at most, their variants included.
pub(super) const MOST_FLOORS: u16 = 300;
const LONGEST_NAME: usize = 40;
const LONGEST_FOE: usize = 100;
const MOST_TRAITS: usize = 2;
const MOST_OFFERS: usize = 4;
const WEIGHT: RangeInclusive<i32> = 1..=100;
const USUAL_WEIGHT: i32 = 10;

const ROOMS: [&str; 30] = [
    "START",
    "WELL",
    "ENTRANCE",
    "MONSTER",
    "ELITE",
    "AMBUSH",
    "WANDERER",
    "PRISONER",
    "BOSS",
    "STAIRS",
    "EXIT",
    "COLLAPSE",
    "TOLL",
    "TRIAL",
    "GATE",
    "SEAL",
    "CHEST",
    "MIMIC",
    "CAMPFIRE",
    "MERCHANT",
    "MERCENARY",
    "MENTOR",
    "ORACLE",
    "FOUNTAIN",
    "SHRINE",
    "EVENT",
    "TRAP",
    "WARP_A",
    "WARP_B",
    "EMPTY",
];
const ENTRIES: [&str; 3] = ["START", "WELL", "ENTRANCE"];
const WELLS: RangeInclusive<usize> = 2..=4;
const ENTRANCES: RangeInclusive<usize> = 2..=3;
const EXITS: [&str; 6] = ["BOSS", "STAIRS", "GATE", "EXIT", "COLLAPSE", "TOLL"];
/// The rooms whose creature may be chosen.
const WITH_FOE: [&str; 6] = [
    "MONSTER", "ELITE", "BOSS", "COLLAPSE", "WANDERER", "PRISONER",
];
/// The rooms that may hold a key of the sealed stairs.
const WITH_KEY: [&str; 3] = ["ELITE", "CHEST", "TRIAL"];
const CHESTS: [&str; 3] = ["BOTH", "GOLD", "GEAR"];
pub(super) const OFFERS: [&str; 3] = ["POTION", "HEAL", "GEAR"];
const TRAITS: [&str; 6] = [
    "ARMORED",
    "VAMPIRIC",
    "SWIFT",
    "THORNY",
    "BERSERK",
    "REGENERATING",
];
const CAPTIVES: [&str; 4] = ["RANDOM", "GOLD", "POTION", "ALLY"];
const MECHANICS: [&str; 5] = ["RANDOM", "NONE", "SHIELD", "SUMMONER", "PHASES"];
const EVENTS: [&str; 6] = [
    "RANDOM",
    "BLOOD_ALTAR",
    "GAMBLER",
    "SPRING",
    "BLACKSMITH",
    "CURSED_PACT",
];
const MODIFIERS: [&str; 7] = [
    "NONE", "FLOODED", "BURNING", "BLESSED", "MIST", "FROST", "MOONLESS",
];
const THEMES: [&str; 8] = [
    "AUTO", "STONE", "MOSS", "CRYPT", "ICE", "FORGE", "ARCANE", "ABYSS",
];
/// What the tower does after its last drawn floor, the usual way first.
const AFTER: [&str; 2] = ["GENERATE", "LOOP"];

/// The one of `choices` that was sent, the first when it is none of them.
fn chosen(sent: Option<&Value>, choices: &[&'static str]) -> &'static str {
    one_of(sent.and_then(Value::as_str).unwrap_or_default(), choices)
}

fn one_of(sent: &str, choices: &[&'static str]) -> &'static str {
    let known = choices.iter().find(|choice| **choice == sent);
    known.or(choices.first()).copied().unwrap_or_default()
}

/// What the tower does after its last drawn floor, as written in its settings.
pub(super) fn after(written: &str) -> &'static str {
    one_of(written, &AFTER)
}

/// Why a floor is refused, for whoever draws it.
type Why = String;

fn why(key: &str) -> Why {
    t(key).into_owned()
}

struct Room {
    x: i32,
    y: i32,
    kind: &'static str,
    has_key: bool,
    shown: Value,
}

impl Room {
    fn of(sent: &Value) -> Result<Self, Why> {
        if !sent.is_object() {
            return Err(why("api.tower_room_invalid"));
        }
        let kind = sent.get("type").and_then(Value::as_str);
        let Some(kind) = ROOMS.into_iter().find(|known| Some(*known) == kind) else {
            return Err(why("api.tower_room_unknown"));
        };
        let place = |key: &str| {
            let at = number(sent.get(key))?;
            // Far out of any floor is as wrong as between two squares.
            (at.fract() == 0.0 && at.abs() <= 1000.0).then_some(at as i32)
        };
        let (Some(x), Some(y)) = (place("x"), place("y")) else {
            return Err(why("api.tower_room_place_invalid"));
        };

        let has_foe = WITH_FOE.contains(&kind);
        let is_trial = kind == "TRIAL";
        let has_power = has_foe || is_trial || kind == "AMBUSH";
        let is_on = |key: &str| sent.get(key) == Some(&Value::Bool(true));
        let has_key = WITH_KEY.contains(&kind) && is_on("key");
        let whole = |key: &str, limits, usual| clamped(sent.get(key), limits, usual);
        let listed = |key: &str| sent.get(key).and_then(Value::as_array);

        let foe = cut(text(sent.get("foe")), LONGEST_FOE);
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
            return Err(why("api.tower_merchant_empty"));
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
pub(super) struct Floor {
    pub(super) name: String,
    width: i32,
    height: i32,
    has_fog: bool,
    modifier: &'static str,
    theme: &'static str,
    is_variant: bool,
    weight: i32,
    rooms: Vec<Room>,
}

impl Floor {
    fn of(sent: &Value) -> Result<Self, Why> {
        if !sent.is_object() {
            return Err(why("api.tower_floor_invalid"));
        }
        let side = |key: &str| clamped(sent.get(key), SIDE, 0);
        let (width, height) = (side("width"), side("height"));
        if width == 0 || height == 0 {
            return Err(tf("api.tower_floor_size", &[*SIDE.start(), *SIDE.end()]));
        }
        let Some(rooms) = sent.get("rooms").and_then(Value::as_array) else {
            return Err(why("api.tower_rooms_invalid"));
        };
        if rooms.len() > MOST_ROOMS {
            return Err(tf("api.tower_too_many_rooms", &[MOST_ROOMS]));
        }
        let rooms: Vec<Room> = rooms.iter().map(Room::of).collect::<Result<_, _>>()?;
        let mut squares: HashMap<(i32, i32), usize> = HashMap::new();
        for (index, room) in rooms.iter().enumerate() {
            for (x, y) in room.squares() {
                if !(0..width).contains(&x) || !(0..height).contains(&y) {
                    return Err(why(if room.kind == "BOSS" {
                        "api.tower_boss_outside"
                    } else {
                        "api.tower_room_outside"
                    }));
                }
                if squares.insert((x, y), index).is_some() {
                    return Err(why("api.tower_rooms_overlap"));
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

    fn shown(&self) -> Value {
        let rooms: Vec<&Value> = self.rooms.iter().map(|room| &room.shown).collect();
        json!({
            "name": self.name,
            "width": self.width,
            "height": self.height,
            "fog": self.has_fog,
            "modifier": self.modifier,
            "theme": self.theme,
            "variant": self.is_variant,
            "weight": self.weight,
            "rooms": rooms,
        })
    }

    /// The print of the floor: its size, and where each kind of room is. The
    /// games keep it, and a floor drawn again starts counting afresh.
    // Bot: `towerLayoutKey` (FNV-1a, in base 36).
    pub(super) fn print(&self) -> String {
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
        return Err(why("api.tower_entries_mixed"));
    }
    if starts > 1 {
        return Err(why("api.tower_too_many_starts"));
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
        return Err(why("api.tower_exit_missing"));
    };
    if exits.next().is_some() {
        return Err(why("api.tower_too_many_exits"));
    }
    let (portals, twins) = (count("WARP_A"), count("WARP_B"));
    if portals > 1 || twins > 1 {
        return Err(why("api.tower_too_many_portals"));
    }
    if portals != twins {
        return Err(why("api.tower_portal_alone"));
    }
    let has_keys = rooms.iter().any(|room| room.has_key);
    let has_seals = count("SEAL") > 0;
    match (exit.kind, has_keys, has_seals) {
        ("STAIRS", false, _) => Err(why("api.tower_keys_missing")),
        (kind, true, _) if kind != "STAIRS" => Err(why("api.tower_keys_useless")),
        ("GATE", _, false) => Err(why("api.tower_seals_missing")),
        (kind, _, true) if kind != "GATE" => Err(why("api.tower_seals_useless")),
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

/// The floors sent by the page, in the order of the climb: one that can't be
/// played refuses them all.
pub(super) fn drawn(sent: &[Value]) -> Result<Vec<Floor>, Why> {
    if sent.len() > usize::from(MOST_FLOORS) {
        return Err(tf("api.tower_too_many_floors", &[MOST_FLOORS]));
    }
    let mut floors = Vec::with_capacity(sent.len());
    for (number, floor) in (1..).zip(sent) {
        let floor = Floor::of(floor).map_err(|why| {
            let number: i32 = number;
            tf("api.tower_floor_refused", &[number.to_string(), why])
        })?;
        floors.push(floor);
    }
    // The first one has no floor before it to be a variant of.
    if let Some(first) = floors.first_mut() {
        first.is_variant = false;
    }
    Ok(floors)
}

/// The drawn floors kept in the database, without those that can't be played.
pub(super) fn read(stored: &Value) -> Vec<Floor> {
    let stored = stored.as_array().into_iter().flatten();
    let mut floors: Vec<Floor> = stored.filter_map(|floor| Floor::of(floor).ok()).collect();
    // The first one has no floor before it to be a variant of.
    if let Some(first) = floors.first_mut() {
        first.is_variant = false;
    }
    floors
}

pub(super) fn shown(floors: &[Floor]) -> Vec<Value> {
    floors.iter().map(Floor::shown).collect()
}

/// The floors in a line of the journal.
pub(super) fn counted(floors: &[Floor]) -> String {
    if floors.is_empty() {
        return "Aucun étage dessiné : étages générés".to_string();
    }
    let rooms: usize = floors.iter().map(|floor| floor.rooms.len()).sum();
    format!("{} carte(s), {rooms} salles", floors.len())
}

/// Where a drawn floor stands in the climb.
pub(super) struct Place {
    pub(super) floor: i32,
    /// The letter of a variant, empty for a floor without any.
    pub(super) variant: String,
    /// The chance of being drawn among the variants, as a percentage.
    pub(super) chance: i32,
}

/// The place of each of the `floors`, in their order.
pub(super) fn places(floors: &[Floor]) -> Vec<Place> {
    // Each floor, with its variants after it.
    let mut groups: Vec<Vec<&Floor>> = Vec::new();
    for floor in floors {
        match groups.last_mut() {
            Some(group) if floor.is_variant => group.push(floor),
            _ => groups.push(vec![floor]),
        }
    }
    let mut places = Vec::with_capacity(floors.len());
    for (floor, group) in (1..).zip(&groups) {
        let total: i32 = group.iter().map(|variant| variant.weight).sum();
        for (letter, variant) in (u32::from(b'A')..).zip(group) {
            let share = f64::from(variant.weight) / f64::from(total);
            let letter = char::from_u32(letter).filter(|_| group.len() > 1);
            places.push(Place {
                floor,
                variant: letter.map(String::from).unwrap_or_default(),
                chance: (share * 100.0).round() as i32,
            });
        }
    }
    places
}
