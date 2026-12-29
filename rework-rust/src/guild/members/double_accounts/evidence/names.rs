//! How close two usernames are.

/// The username without the digits and the signs it ends with.
pub(super) fn base_of(username: &str) -> String {
    username
        .to_lowercase()
        .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '_' | '.' | '-'))
        .to_string()
}

/// From 0 to 1, by the letters to change to go from one to the other.
pub(super) fn likeness(first: &str, second: &str) -> f64 {
    let first: Vec<char> = first.to_lowercase().chars().collect();
    let second: Vec<char> = second.to_lowercase().chars().collect();
    let longest = first.len().max(second.len());
    if longest == 0 {
        return 1.0;
    }
    1.0 - changes_between(&first, &second) as f64 / longest as f64
}

/// The Levenshtein distance.
fn changes_between(first: &[char], second: &[char]) -> usize {
    let mut above: Vec<usize> = (0..=second.len()).collect();
    for (row, letter) in first.iter().enumerate() {
        let mut line = Vec::with_capacity(above.len());
        let mut left = row + 1;
        line.push(left);
        for (column, other) in second.iter().enumerate() {
            let replaced = above[column] + usize::from(letter != other);
            left = replaced.min(above[column + 1] + 1).min(left + 1);
            line.push(left);
        }
        above = line;
    }
    above[second.len()]
}
