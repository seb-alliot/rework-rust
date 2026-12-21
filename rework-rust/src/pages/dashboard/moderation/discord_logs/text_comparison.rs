//! Two versions of a text, line by line and side by side: the lines they share
//! face each other (`packages/shared/src/textDiff.ts`).
use runique::prelude::Serialize;

/// Above it, comparing costs too much: one text replaces the other.
const MOST_LINES: usize = 400;

#[derive(Serialize)]
pub struct Comparison {
    added: usize,
    removed: usize,
    rows: Vec<Row>,
}

#[derive(Serialize, Default, Debug, PartialEq)]
struct Row {
    before: Option<Line>,
    after: Option<Line>,
}

#[derive(Serialize, Debug, PartialEq)]
struct Line {
    number: usize,
    text: String,
    /// Not in the other version.
    is_changed: bool,
}

/// Where a line is, from 0: in both texts, or in one.
enum Step {
    Kept(usize, usize),
    Removed(usize),
    Added(usize),
}

impl Comparison {
    pub fn of(before: &str, after: &str) -> Self {
        let (before, after) = (lines_of(before), lines_of(after));
        let line = |lines: &[&str], at: usize, is_changed| {
            Some(Line {
                number: at + 1,
                text: lines[at].to_string(),
                is_changed,
            })
        };
        let mut compared = Self {
            added: 0,
            removed: 0,
            rows: Vec::new(),
        };
        // The lines removed that wait for the added one that takes their place.
        let mut alone = 0;
        let mut was_added = false;
        for step in steps(&before, &after) {
            let is_added = matches!(step, Step::Added(_));
            if was_added && !is_added {
                alone = 0;
            }
            was_added = is_added;
            match step {
                Step::Kept(old, new) => {
                    alone = 0;
                    compared.rows.push(Row {
                        before: line(&before, old, false),
                        after: line(&after, new, false),
                    });
                }
                Step::Removed(old) => {
                    alone += 1;
                    compared.removed += 1;
                    compared.rows.push(Row {
                        before: line(&before, old, true),
                        after: None,
                    });
                }
                Step::Added(new) => {
                    compared.added += 1;
                    let after = line(&after, new, true);
                    let place = compared.rows.len() - alone;
                    if let Some(row) = compared.rows.get_mut(place) {
                        row.after = after;
                        alone -= 1;
                    } else {
                        compared.rows.push(Row {
                            before: None,
                            after,
                        });
                    }
                }
            }
        }
        compared
    }
}

fn lines_of(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

/// From one text to the other, keeping as many lines as possible.
fn steps(before: &[&str], after: &[&str]) -> Vec<Step> {
    let mut steps = Vec::new();
    let (mut old, mut new) = (0, 0);
    if before.len() <= MOST_LINES && after.len() <= MOST_LINES {
        let shared = shared_lines(before, after);
        while old < before.len() && new < after.len() {
            if before[old] == after[new] {
                steps.push(Step::Kept(old, new));
                old += 1;
                new += 1;
            } else if shared[old + 1][new] >= shared[old][new + 1] {
                steps.push(Step::Removed(old));
                old += 1;
            } else {
                steps.push(Step::Added(new));
                new += 1;
            }
        }
    }
    steps.extend((old..before.len()).map(Step::Removed));
    steps.extend((new..after.len()).map(Step::Added));
    steps
}

/// How many lines can be kept from the line `[old][new]` on.
fn shared_lines(before: &[&str], after: &[&str]) -> Vec<Vec<usize>> {
    let mut shared = vec![vec![0; after.len() + 1]; before.len() + 1];
    for old in (0..before.len()).rev() {
        for new in (0..after.len()).rev() {
            shared[old][new] = if before[old] == after[new] {
                shared[old + 1][new + 1] + 1
            } else {
                shared[old + 1][new].max(shared[old][new + 1])
            };
        }
    }
    shared
}
