//! The matches of the first round picked by hand, or the group or the lobby of
//! each. `tournament_hand_layout.js` puts the rooms together from the picks.
use runique::prelude::serde_json::{self, json};
use runique::prelude::*;

use super::{
    answer::{Phase, PhaseKind, PhaseView, Tournament},
    labels::{group_name, phase_name, text_of},
    studio::next_power_of_two,
};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// As `components/tournaments/hand_layout.html` takes it.
#[derive(Serialize)]
pub struct HandLayout {
    phase: String,
    description: String,
    /// Where closing leads.
    close: String,
    writes: String,
    /// `pairs`, `groups` or `lobbies`.
    kind: &'static str,
    entrants: Vec<Placed>,
    boxes: Vec<String>,
    /// Every phase, in JSON: the bot takes them all.
    phases: String,
    /// The one it is about.
    index: usize,
    /// What gives the phase back to the automatic order; `None` when it has it.
    reset: Option<String>,
}

#[derive(Serialize)]
struct Placed {
    id: String,
    seed: i64,
    name: String,
    label: String,
    /// The number of its box; empty when it has none.
    room: String,
}

impl HandLayout {
    /// `api`: that of the tournament.
    pub fn of(
        tournament: &Tournament,
        index: usize,
        view: &PhaseView,
        api: &str,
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
        let (kind, description) = if view.kind.has_pairs() {
            ("pairs", "trn_layout_desc_pairs")
        } else if view.kind == PhaseKind::Groups {
            ("groups", "trn_layout_desc_rooms")
        } else {
            ("lobbies", "trn_layout_desc_rooms")
        };
        let phases = tournament.phases.as_slice();
        Self {
            phase: phase_name(&view.name, index),
            description: text(description),
            close: close.to_owned(),
            writes: format!("PATCH {api}"),
            kind,
            entrants: entrants
                .into_iter()
                .map(|entrant| Placed {
                    room: rooms
                        .get(entrant.id.as_str())
                        .map(usize::to_string)
                        .unwrap_or_default(),
                    label: text_with("trn_layout_box_of", &[("name", &entrant.name)]),
                    id: entrant.id.clone(),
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
            phases: serde_json::to_string(phases).unwrap_or_default(),
            index,
            reset: settings
                .is_some_and(|phase| phase.layout.is_some())
                .then(|| without_layout(phases, index)),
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

fn without_layout(phases: &[Phase], index: usize) -> String {
    let mut phases = phases.to_vec();
    phases[index].layout = None;
    json!({ "phases": phases }).to_string()
}
