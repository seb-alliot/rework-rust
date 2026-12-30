//! The keywords of Discord's AutoMod, found as it finds them (`censorship.ts`): a word
//! must be whole, and a star at one of its ends takes the rest of the word there.

/// A keyword, ready to be looked for.
struct Keyword {
    core: Vec<char>,
    takes_before: bool,
    takes_after: bool,
}

impl Keyword {
    /// `None` for one made of stars alone.
    fn read(written: &str) -> Option<Self> {
        let written = written.trim();
        let core: Vec<char> = written.trim_matches('*').chars().map(folded).collect();
        (!core.is_empty()).then(|| Self {
            core,
            takes_before: written.starts_with('*'),
            takes_after: written.ends_with('*'),
        })
    }

    /// Where the keyword whose core is at `start` ends; `None` when it isn't there.
    fn end_at(&self, text: &[char], start: usize) -> Option<usize> {
        let end = start + self.core.len();
        let found = text.get(start..end)?;
        if !found.iter().zip(&self.core).all(|(a, b)| folded(*a) == *b) {
            return None;
        }
        if self.takes_after {
            return Some(end_of_word(text, end));
        }
        let goes_on = text.get(end).is_some_and(|next| next.is_alphanumeric());
        (!goes_on).then_some(end)
    }

    /// The first occurrence that starts at `from` or after it.
    fn first_from(&self, text: &[char], from: usize) -> Option<(usize, usize)> {
        let mut start = from;
        while start < text.len() {
            if self.takes_before {
                // As much as can be taken: the last core of the word.
                let last = end_of_word(text, start);
                let end = (start..=last)
                    .rev()
                    .find_map(|core| self.end_at(text, core));
                if let Some(end) = end {
                    return Some((start, end));
                }
                start = last + 1;
                continue;
            }
            let is_inside = start > 0 && text[start - 1].is_alphanumeric();
            if !is_inside && let Some(end) = self.end_at(text, start) {
                return Some((start, end));
            }
            start += 1;
        }
        None
    }
}

/// Where the space after `from` is, or the end.
fn end_of_word(text: &[char], from: usize) -> usize {
    let word = text[from..].iter().take_while(|next| !next.is_whitespace());
    from + word.count()
}

/// Without its case, when that stays one character.
fn folded(letter: char) -> char {
    let mut upper = letter.to_uppercase();
    let upper = match (upper.next(), upper.next()) {
        (Some(upper), None) => upper,
        _ => letter,
    };
    let mut lower = upper.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(lower), None) => lower,
        _ => upper,
    }
}

/// Whether `text` holds one of `refused`, in a word that no keyword of `allowed` is in.
pub(super) fn is_refused(text: &str, refused: &[String], allowed: &[String]) -> bool {
    let read = |written: &[String]| -> Vec<Keyword> {
        written
            .iter()
            .filter_map(|one| Keyword::read(one))
            .collect()
    };
    let allowed = read(allowed);
    let text: Vec<char> = text.chars().collect();
    read(refused).iter().any(|keyword| {
        let mut from = 0;
        while let Some((start, end)) = keyword.first_from(&text, from) {
            let found = &text[start..end];
            let is_allowed = |allow: &Keyword| allow.first_from(found, 0).is_some();
            if !allowed.iter().any(is_allowed) {
                return true;
            }
            from = end;
        }
        false
    })
}
