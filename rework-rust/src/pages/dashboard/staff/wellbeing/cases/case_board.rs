//! The cases in columns: open, the steps the cell added, watched, closed. The
//! script fills them from the lines of the list.
use runique::prelude::*;
use std::borrow::Cow;

use super::labels;
use crate::saved::Status;

/// The most steps a cell adds, as the bot counts them.
const MOST_STAGES: usize = 6;

/// As `wb_case_board` of `components/wellbeing/case_board.html` takes it.
#[derive(Serialize)]
pub struct Board<'a> {
    columns: Vec<Column<'a>>,
    /// The cell moves the cases and names its steps; the direction, under an
    /// emergency access, only reads.
    may_write: bool,
    may_add: bool,
}

#[derive(Serialize)]
struct Column<'a> {
    /// The code of a status, or the id of a step.
    id: &'a str,
    label: Cow<'a, str>,
    tone: &'static str,
    is_stage: bool,
}

impl<'a> Board<'a> {
    pub fn of(status: &'a Status) -> Self {
        let of_status = |code: &'static str| Column {
            id: code,
            label: labels::status(code).into(),
            tone: labels::status_tone(code),
            is_stage: false,
        };
        let stages = status.board_columns.iter().map(|stage| Column {
            id: &stage.id,
            label: Cow::Borrowed(&stage.label),
            tone: "primary",
            is_stage: true,
        });
        Self {
            columns: [of_status("OPEN")]
                .into_iter()
                .chain(stages)
                .chain([of_status("MONITORING"), of_status("CLOSED")])
                .collect(),
            may_write: status.can_write_cases,
            may_add: status.can_write_cases && status.board_columns.len() < MOST_STAGES,
        }
    }
}
