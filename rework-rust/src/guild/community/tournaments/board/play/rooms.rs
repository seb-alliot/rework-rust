//! Who plays whom, and in which room.
use runique::prelude::{HashMap, HashSet};

use super::{Input, Keys};
use crate::board::{Entrant, LayoutState, phases::Layout};

/// Everybody by key, then by seed; `None` when someone still plays.
pub fn order_by(entrants: &[Entrant], keys: &Keys) -> Option<Vec<Entrant>> {
    let mut order: Vec<(i64, &Entrant)> = entrants
        .iter()
        .map(|entrant| Some((*keys.get(&entrant.id)?, entrant)))
        .collect::<Option<_>>()?;
    order.sort_by_key(|(key, entrant)| (-key, entrant.seed));
    Some(
        order
            .into_iter()
            .map(|(_, entrant)| entrant.clone())
            .collect(),
    )
}

/// A layout with the entrants it names.
pub struct Picked {
    pub rooms: Option<Vec<Vec<Option<Entrant>>>>,
    pub state: LayoutState,
}

impl Picked {
    /// The rooms of a layout without empty places.
    pub fn full_rooms(&self) -> Option<Vec<Vec<Entrant>>> {
        let rooms = self.rooms.as_ref()?.iter();
        Some(
            rooms
                .map(|room| room.iter().flatten().cloned().collect())
                .collect(),
        )
    }
}

/// The layout, when `fits` takes each of its rooms and they hold each entrant
/// once.
fn fitting_layout(
    layout: Option<&Layout>,
    entrants: &[Entrant],
    fits: impl Fn(&[Option<String>]) -> bool,
) -> Picked {
    let Some(layout) = layout else {
        return Picked {
            rooms: None,
            state: LayoutState::Auto,
        };
    };
    let by_id: HashMap<&str, &Entrant> = entrants
        .iter()
        .filter(|entrant| !entrant.placeholder)
        .map(|entrant| (entrant.id.as_str(), entrant))
        .collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut place = |id: &'_ Option<String>| -> Option<Option<Entrant>> {
        let Some(id) = id else {
            return Some(None);
        };
        let entrant = *by_id.get(id.as_str())?;
        seen.insert(entrant.id.as_str())
            .then(|| Some(entrant.clone()))
    };
    let rooms: Option<Vec<Vec<Option<Entrant>>>> = layout
        .iter()
        .map(|room| {
            if fits(room) {
                room.iter().map(&mut place).collect()
            } else {
                None
            }
        })
        .collect();
    let rooms = rooms.filter(|_| seen.len() == entrants.len());
    let state = if rooms.is_some() {
        LayoutState::Manual
    } else {
        LayoutState::Ignored
    };
    Picked { rooms, state }
}

/// Matches of two places, one of them empty at most.
pub fn picked_pairs(input: &Input<'_>) -> Picked {
    fitting_layout(input.phase.layout.as_ref(), input.entrants, |room| {
        room.len() == 2 && room.iter().any(Option::is_some)
    })
}

/// Groups or lobbies of at least `smallest` players.
pub fn picked_rooms(input: &Input<'_>, smallest: usize) -> Picked {
    fitting_layout(input.phase.layout.as_ref(), input.entrants, |room| {
        room.len() >= smallest && room.iter().all(Option::is_some)
    })
}
