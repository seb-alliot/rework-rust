//! Two versions of a text, line by line (`packages/shared/src/textDiff.ts`).
use runique::prelude::Serialize;

/// Above it, comparing costs too much: one text replaces the other.
const MOST_LINES: usize = 400;

/// A line of both versions, or of one.
#[derive(Serialize)]
pub struct ChangedLine {
    /// `added`, `removed`, or empty for a line of both.
    kind: &'static str,
    text: String,
}

impl ChangedLine {
    pub fn same(text: String) -> Self {
        Self { kind: "", text }
    }
}

/// Where a line is, from 0: in both texts, found in the first, or in one.
enum Step {
    Kept(usize),
    Removed(usize),
    Added(usize),
}

/// The lines of both versions, in the order they are read.
pub fn changed_lines(before: &str, after: &str) -> Vec<ChangedLine> {
    let (before, after) = (lines_of(before), lines_of(after));
    steps(&before, &after)
        .into_iter()
        .map(|step| {
            let (kind, text) = match step {
                Step::Kept(old) => ("", before[old]),
                Step::Removed(old) => ("removed", before[old]),
                Step::Added(new) => ("added", after[new]),
            };
            ChangedLine {
                kind,
                text: text.to_string(),
            }
        })
        .collect()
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
                steps.push(Step::Kept(old));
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
