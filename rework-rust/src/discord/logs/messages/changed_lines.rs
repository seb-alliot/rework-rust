//! The lines that differ between two versions of a long message (`utils/logDiff.ts`).
use base_writing::sent_values::length;

/// Up to it, both versions are shown whole.
const LONGEST_WHOLE: usize = 900;
/// The longest value of a field.
const LONGEST: usize = 1024;
/// Past it, comparing line by line would cost too much.
const MOST_LINES: usize = 400;
const OPEN: &str = "```diff\n";
const CLOSE: &str = "\n```";
/// Kept for the count of the lines left out.
const ROOM: usize = 20;

pub(super) fn fit_whole(before: &str, after: &str) -> bool {
    length(before) <= LONGEST_WHOLE && length(after) <= LONGEST_WHOLE
}

/// The lines taken off and added, as Discord colours them; how many didn't fit.
pub(super) fn changed_lines(before: &str, after: &str) -> String {
    let budget = LONGEST - length(OPEN) - length(CLOSE) - ROOM;
    let mut shown: Vec<String> = Vec::new();
    let mut used = 0;
    let mut hidden = 0;
    for (mark, line) in differences(before, after) {
        // Three backticks would close the block.
        let line = format!("{mark} {}", line.replace("```", "`\u{200b}``"));
        let taken = length(&line) + 1;
        if used + taken > budget {
            hidden += 1;
        } else {
            used += taken;
            shown.push(line);
        }
    }
    let rest = match hidden {
        0 => String::new(),
        1 => "\n… 1 ligne de plus".to_string(),
        hidden => format!("\n… {hidden} lignes de plus"),
    };
    format!("{OPEN}{}{rest}{CLOSE}", shown.join("\n"))
}

/// Each line that isn't in both, with `-` or `+`.
fn differences<'a>(before: &'a str, after: &'a str) -> Vec<(char, &'a str)> {
    let old: Vec<&str> = before.split('\n').collect();
    let new: Vec<&str> = after.split('\n').collect();
    let removed = |line: &&'a str| ('-', *line);
    let added = |line: &&'a str| ('+', *line);
    if old.len() > MOST_LINES || new.len() > MOST_LINES {
        let removed = old.iter().map(removed);
        return removed.chain(new.iter().map(added)).collect();
    }

    let common = longest_common(&old, &new);
    let mut found = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            i += 1;
            j += 1;
        } else if common[i + 1][j] >= common[i][j + 1] {
            found.push(removed(&old[i]));
            i += 1;
        } else {
            found.push(added(&new[j]));
            j += 1;
        }
    }
    found.extend(old[i..].iter().map(removed));
    found.extend(new[j..].iter().map(added));
    found
}

/// How many lines the ends of both have in common, from each pair of places.
fn longest_common(old: &[&str], new: &[&str]) -> Vec<Vec<u16>> {
    let mut common = vec![vec![0_u16; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            common[i][j] = if old[i] == new[j] {
                common[i + 1][j + 1] + 1
            } else {
                Ord::max(common[i + 1][j], common[i][j + 1])
            };
        }
    }
    common
}
