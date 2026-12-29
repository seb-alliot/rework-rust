//! Cutting a text too long for one message of Discord.

/// `text` in parts of `longest` characters at most, cut at a line break, else at
/// a space, when one is found in the second half of a part.
pub fn in_parts(text: &str, longest: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = text.trim();
    while let Some((end, _)) = rest.char_indices().nth(longest) {
        let head = &rest[..end];
        let half = head.char_indices().nth(longest / 2).map_or(0, |(at, _)| at);
        let clean = |mark: char| head.rfind(mark).filter(|at| *at >= half);
        let cut = clean('\n')
            .or_else(|| clean(' '))
            .filter(|at| *at > 0)
            .unwrap_or(end);
        parts.push(rest[..cut].trim().to_string());
        rest = rest[cut..].trim();
    }
    if !rest.is_empty() || parts.is_empty() {
        parts.push(rest.to_string());
    }
    parts
}
