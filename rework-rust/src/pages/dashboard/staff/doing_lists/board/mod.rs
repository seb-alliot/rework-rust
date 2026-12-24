//! A list as a board: its steps side by side, their cards under them.
mod cards;
mod known;
mod steps;

use std::collections::HashMap;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{Rights, saved::Card};
use steps::{ShownStep, shown_step};

pub use known::Known;
pub use steps::StepForm;

/// `2/5`, in green once everything is done.
#[derive(Serialize)]
pub struct Progress {
    text: String,
    is_complete: bool,
}

impl Progress {
    /// `None` when there is nothing to count.
    pub fn of(done: usize, total: usize) -> Option<Self> {
        (total > 0).then(|| Self {
            text: format!("{done}/{total}"),
            is_complete: done == total,
        })
    }
}

/// What `components/doing_lists/board.html` shows.
#[derive(Serialize)]
pub struct Board {
    /// The page of the list, under which it is written.
    here: String,
    steps: Vec<ShownStep>,
    /// The list takes elements of other modules and has no card yet.
    tells_how_to_pin: bool,
}

/// What the cards of a board are drawn with.
pub struct Reader<'a> {
    /// The page of the list.
    pub here: &'a str,
    pub rights: Rights,
    /// The id of who reads the page.
    pub member_id: &'a str,
    pub zone: &'a Tz,
}

impl Board {
    pub fn of(known: &Known, modules: &[String], reader: &Reader) -> Self {
        let cards_by_id: HashMap<&str, &Card> = known
            .cards
            .iter()
            .map(|card| (card.id.as_str(), card))
            .collect();
        let steps = known
            .steps
            .iter()
            .enumerate()
            .map(|(at, step)| shown_step(known, step, at, &cards_by_id, reader))
            .collect();
        Self {
            here: reader.here.to_string(),
            steps,
            tells_how_to_pin: !modules.is_empty() && known.cards.is_empty(),
        }
    }
}
