//! The order JavaScript's `localeCompare` puts names in: the letters first,
//! whatever their accents and their case, then the accents, then the case.
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// What isn't a letter or a digit, in the order of the Unicode collation; the
/// rest of the symbols, emojis included, follows.
const SYMBOLS: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~";
const MONEY: &str = "$£¥₤₩₪₫€₱₴₹₽₿";
/// The accents, in the order of the Unicode collation: acute, grave, breve,
/// circumflex, caron, ring, diaeresis, double acute, tilde, dot above.
const ACCENTS: &str = "\u{301}\u{300}\u{306}\u{302}\u{30c}\u{30a}\u{308}\u{30b}\u{303}\u{307}";
/// The accent `ø`, `ł` and `đ` are written with.
const STROKE: char = '\u{338}';

/// The place of a name: its letters, then its accents, then its case.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    letters: Vec<(u8, u32)>,
    accents: Vec<u32>,
    cases: Vec<u8>,
}

fn rank_in(list: &str, wanted: char) -> Option<u32> {
    let at = list.chars().position(|known| known == wanted)?;
    u32::try_from(at).ok()
}

/// The place of a character among all of them: symbols, money, digits, letters.
fn rank(c: char) -> (u8, u32) {
    // After what is listed.
    let others = 0x100 + u32::from(c);
    if c.is_alphabetic() {
        (3, u32::from(c))
    } else if c.is_numeric() {
        (2, u32::from(c))
    } else if let Some(at) = rank_in(MONEY, c) {
        (1, at)
    } else if c.is_whitespace() {
        (0, 0)
    } else {
        (0, rank_in(SYMBOLS, c).unwrap_or(others))
    }
}

/// What draws nothing by itself: joiners, directions, the variants of emojis.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
    ) || (c.is_control() && !c.is_whitespace())
}

/// The letters a character is sorted as, in lower case.
fn sorted_as(c: char) -> impl Iterator<Item = char> {
    let pair = match c {
        'ß' | 'ẞ' => Some(['s', 's']),
        'æ' | 'Æ' => Some(['a', 'e']),
        'œ' | 'Œ' => Some(['o', 'e']),
        'ø' | 'Ø' => Some(['o', STROKE]),
        'ł' | 'Ł' => Some(['l', STROKE]),
        'đ' | 'Đ' => Some(['d', STROKE]),
        _ => None,
    };
    let alone = pair.is_none().then(|| c.to_lowercase());
    pair.into_iter()
        .flatten()
        .chain(alone.into_iter().flatten())
}

/// To sort by name as `a.localeCompare(b)` does: the smallest first.
pub fn place_of(name: &str) -> Place {
    let mut place = Place {
        letters: Vec::with_capacity(name.len()),
        accents: Vec::with_capacity(name.len()),
        cases: Vec::with_capacity(name.len()),
    };
    for written in name.chars().filter(|c| !is_invisible(*c)) {
        // Letters drawn otherwise (𝓐, Ａ) are sorted as plain ones, after them.
        let is_drawn = !written.is_ascii()
            && !std::iter::once(written)
                .nfd()
                .eq(std::iter::once(written).nfkd());
        for c in std::iter::once(written).nfkd() {
            let case = u8::from(c.is_uppercase()) * 2 + u8::from(is_drawn);
            for letter in sorted_as(c) {
                if is_combining_mark(letter) {
                    let known = rank_in(ACCENTS, letter).map(|at| at + 1);
                    place.accents.push(known.unwrap_or(u32::from(letter)));
                } else {
                    place.letters.push(rank(letter));
                    place.accents.push(0);
                }
                place.cases.push(case);
            }
        }
    }
    place
}
