//! The cases in columns: open, the steps the cell added, watched, closed. The
//! script fills them from the lines of the list.
use runique::prelude::*;

use super::labels;
use super::saved::Status;

/// The most steps a cell adds, as the bot counts them.
const MOST_STAGES: usize = 6;

/// As `wb_case_board` of `components/wellbeing/case_board.html` takes it.
#[derive(Serialize)]
pub struct Board {
    columns: Vec<Column>,
    /// The cell moves the cases and names its steps; the direction, under an
    /// emergency access, only reads.
    may_write: bool,
    may_add: bool,
}

#[derive(Serialize)]
struct Column {
    /// The code of a status, or the id of a step.
    id: String,
    label: String,
    tone: &'static str,
    is_stage: bool,
}

impl Board {
    pub fn of(status: &Status) -> Self {
        let of_status = |code: &str| Column {
            id: code.to_string(),
            label: labels::status(code),
            tone: labels::status_tone(code),
            is_stage: false,
        };
        let stages = status.board_columns.iter().map(|stage| Column {
            id: stage.id.clone(),
            label: stage.label.clone(),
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
