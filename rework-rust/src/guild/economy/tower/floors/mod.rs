//! The floors drawn for the Tower, read again as the bot reads them
//! (`rpgTowerMap.ts`): one that no longer passes the checks is left out
//! instead of closing the whole tower.
//!
//! A floor is a grid of rooms, two rooms touching by a side being linked. The
//! guardian holds a room of two by two, from its top left corner.
mod drawing_rules;
mod floor;

use crate::tower::floors::floor::ShownFloorPlan;
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use floor::Why;

pub(super) use drawing_rules::{MOST_FLOORS, MOST_ROOMS, SIDE};
pub(super) use floor::Floor;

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

pub(super) fn floors_as_json(floors: &[Floor]) -> Vec<ShownFloorPlan<'_>> {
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
