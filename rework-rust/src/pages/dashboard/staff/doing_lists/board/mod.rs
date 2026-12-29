//! A list as a board: its steps side by side, their cards under them.
mod cards;
mod known;
mod steps;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::Rights;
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
pub struct Board<'a> {
    /// The page of the list, under which it is written.
    here: &'a str,
    steps: Vec<ShownStep<'a>>,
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

impl<'a> Board<'a> {
    pub fn of(known: &Known<'a>, modules: &[String], reader: &Reader<'a>) -> Self {
        let steps = known
            .steps
            .iter()
            .enumerate()
            .map(|(at, step)| shown_step(known, step, at, reader))
            .collect();
        Self {
            here: reader.here,
            steps,
            tells_how_to_pin: !modules.is_empty() && known.cards.is_empty(),
        }
    }
}
