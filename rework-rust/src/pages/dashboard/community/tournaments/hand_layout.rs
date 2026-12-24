//! The matches of the first round picked by hand, or the group or the lobby of
//! each. `tournament_hand_layout.js` says what is wrong with the picks as they are made.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::{
    answer::{Layout, PhaseKind, PhaseView, Tournament},
    labels::{group_name, phase_name, text_of},
    studio::next_power_of_two,
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// As `components/tournaments/hand_layout.html` takes it.
#[derive(Serialize)]
pub struct HandLayout {
    phase: String,
    description: String,
    /// Where closing leads.
    close: String,
    /// Where the picks are sent.
    sends: String,
    /// `pairs`, `groups` or `lobbies`.
    kind: &'static str,
    entrants: Vec<Placed>,
    boxes: Vec<String>,
    /// It may go back to the automatic order.
    is_picked: bool,
}

#[derive(Serialize)]
struct Placed {
    /// The name of its list.
    field: String,
    seed: i64,
    name: String,
    label: String,
    /// The number of its box; empty when it has none.
    room: String,
}

impl HandLayout {
    /// `address`: where what changes the tournament is sent.
    pub fn of(
        tournament: &Tournament,
        index: usize,
        view: &PhaseView,
        address: &str,
        close: &str,
    ) -> Self {
        let entrants: Vec<_> = view
            .entrants
            .iter()
            .filter(|entrant| !entrant.placeholder)
            .collect();
        let rooms = rooms(view);
        let settings = tournament.phases.get(index);
        let group_count = settings.map_or(1, |phase| phase.group_count);
        let lobby_size = settings.map_or(1, |phase| phase.lobby_size).max(1);
        let count = entrants.len() as i64;
        let boxes = match view.kind {
            PhaseKind::Single | PhaseKind::Double => next_power_of_two(count) / 2,
            PhaseKind::Swiss => (count + 1) / 2,
            PhaseKind::Groups => group_count,
            PhaseKind::Points | PhaseKind::Heats => (count + lobby_size - 1) / lobby_size,
        };
        let kind = rooms_of(view.kind);
        let description = if kind == "pairs" {
            "trn_layout_desc_pairs"
        } else {
            "trn_layout_desc_rooms"
        };
        Self {
            phase: phase_name(&view.name, index),
            description: text(description),
            close: close.to_owned(),
            sends: format!("{address}/layout/{index}"),
            kind,
            entrants: entrants
                .into_iter()
                .map(|entrant| Placed {
                    room: rooms
                        .get(entrant.id.as_str())
                        .map(usize::to_string)
                        .unwrap_or_default(),
                    label: text_with("trn_layout_box_of", &[("name", &entrant.name)]),
                    field: room_field(&entrant.id),
                    seed: entrant.seed,
                    name: entrant.name.clone(),
                })
                .collect(),
            boxes: (0..boxes)
                .map(|room| match kind {
                    "pairs" => text_of("trn_layout_match", &[("n", room + 1)]),
                    "groups" => group_name(room as usize),
                    _ => text_of("trn_lobby", &[("n", room + 1)]),
                })
                .collect(),
            is_picked: settings.is_some_and(|phase| phase.layout.is_some()),
        }
    }
}

/// The box of each today, read on the first round.
fn rooms(view: &PhaseView) -> HashMap<&str, usize> {
    let mut rooms = HashMap::new();
    if view.kind == PhaseKind::Groups {
        for (room, stage) in view.stages.iter().enumerate() {
            let rows = stage.table.iter().flatten();
            rooms.extend(rows.map(|row| (row.entrant.id.as_str(), room)));
        }
    } else if let Some(round) = view.stages.first().and_then(|stage| stage.rounds.first()) {
        for (room, played) in round.iter().enumerate() {
            let players = played.slots.iter().flatten();
            rooms.extend(players.map(|entrant| (entrant.id.as_str(), room)));
        }
    }
    rooms
}

/// The matches picked in the form, or why they can't be. `room_of`: the number
/// written for an entrant.
pub fn picked_matches(
    view: &PhaseView,
    room_of: impl Fn(&str) -> Option<usize>,
) -> Result<Layout, String> {
    let kind = rooms_of(view.kind);
    let mut rooms = BTreeMap::<usize, Vec<Option<String>>>::new();
    for entrant in view.entrants.iter().filter(|entrant| !entrant.placeholder) {
        let Some(room) = room_of(&room_field(&entrant.id)) else {
            return Err(text("trn_layout_missing"));
        };
        rooms
            .entry(room)
            .or_default()
            .push(Some(entrant.id.clone()));
    }
    if kind == "pairs" && rooms.values().any(|room| room.len() > 2) {
        return Err(text("trn_layout_pair_full"));
    }
    if kind == "groups" && rooms.values().any(|room| room.len() == 1) {
        return Err(text("trn_layout_group_alone"));
    }
    // Alone in a match, an entrant goes through.
    let filled = rooms.into_values().map(|mut room| {
        if kind == "pairs" && room.len() == 1 {
            room.push(None);
        }
        room
    });
    Ok(filled.collect())
}

/// What the entrants of a phase are put in: `pairs`, `groups` or `lobbies`.
fn rooms_of(kind: PhaseKind) -> &'static str {
    if kind.has_pairs() {
        "pairs"
    } else if kind == PhaseKind::Groups {
        "groups"
    } else {
        "lobbies"
    }
}

fn room_field(entrant_id: &str) -> String {
    format!("room_{entrant_id}")
}
