//! The regular expressions a server's staff writes: the bot runs them with JavaScript's
//! engine, on every message. Whether it can read one, and whether one could hold it for
//! minutes (`regexSafety.ts`).
const fn unit(letter: char) -> u16 {
    letter as u16
}

/// Whether `pattern` names a group it met before: `\1`, `\k<name>`.
pub fn refers_back(pattern: &str) -> bool {
    let units: Vec<u16> = pattern.encode_utf16().collect();
    let is_numbered = units
        .windows(2)
        .any(|pair| pair[0] == unit('\\') && (unit('1')..=unit('9')).contains(&pair[1]));
    is_numbered || pattern.contains("\\k<")
}

/// Whether `pattern` holds a form that backtracks without end: a quantifier on a group
/// which holds one, an alternative under a quantifier, a reference to a group.
pub fn is_unsafe(pattern: &str) -> bool {
    if refers_back(pattern) {
        return true;
    }
    let units: Vec<u16> = pattern.encode_utf16().collect();
    let starts = (0..units.len()).filter(|at| units[*at] == unit('('));
    let mut starts = starts.map(|start| &units[start + 1..]);
    starts.any(is_group_unsafe)
}

/// Whether the group before `rest` holds no other one and repeats what repeats or chooses.
fn is_group_unsafe(rest: &[u16]) -> bool {
    let (mut repeats, mut chooses) = (false, false);
    let mut at = 0;
    while let Some(&letter) = rest.get(at) {
        if letter == unit('\\') {
            at += 2;
        } else if letter == unit('(') {
            return false;
        } else if letter == unit(')') {
            let after = &rest[at + 1..];
            let (is_open, is_any) = match Braces::at(after) {
                Some(braces) => (braces.has_comma, true),
                None => (is_star_or_plus(after), is_star_or_plus(after)),
            };
            return repeats && is_any || chooses && is_open;
        } else {
            chooses |= letter == unit('|');
            repeats |= is_star_or_plus(&rest[at..])
                || Braces::at(&rest[at..]).is_some_and(|braces| braces.has_comma);
            at += 1;
        }
    }
    false
}

fn is_star_or_plus(rest: &[u16]) -> bool {
    matches!(rest.first(), Some(letter) if *letter == unit('*') || *letter == unit('+'))
}

/// `{2}`, `{2,}` or `{2,5}`.
struct Braces {
    length: usize,
    has_comma: bool,
    is_in_order: bool,
}

impl Braces {
    fn at(rest: &[u16]) -> Option<Self> {
        let end = rest.iter().position(|letter| *letter == unit('}'))?;
        let inside = String::from_utf16(rest.get(1..end)?).ok()?;
        if rest[0] != unit('{') {
            return None;
        }
        let (least, most) = match inside.split_once(',') {
            Some((least, most)) => (least, Some(most)),
            None => (inside.as_str(), None),
        };
        let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        if least.is_empty() || !is_number(least) || !most.is_none_or(is_number) {
            return None;
        }
        // Compared as they are written: they may hold any number of digits.
        let order = |text: &str| {
            let digits = text.trim_start_matches('0').to_string();
            (digits.len(), digits)
        };
        let is_in_order = match most {
            Some(most) if !most.is_empty() => order(least) <= order(most),
            _ => true,
        };
        Some(Self {
            length: end + 1,
            has_comma: most.is_some(),
            is_in_order,
        })
    }
}

/// Whether JavaScript reads `pattern`, without its `u` flag: it then takes much of what
/// other engines refuse, a lone `{` or an unknown escape.
pub fn is_readable(pattern: &str) -> bool {
    let units: Vec<u16> = pattern.encode_utf16().collect();
    let mut reader = Reader {
        units: &units,
        at: 0,
        names: Vec::new(),
    };
    reader.alternatives().is_some() && reader.at == units.len()
}

/// Reads a pattern from its start; `None` where it is wrong.
struct Reader<'a> {
    units: &'a [u16],
    at: usize,
    /// Those of the groups met so far.
    names: Vec<&'a [u16]>,
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a [u16] {
        &self.units[self.at..]
    }

    fn takes(&mut self, text: &str) -> bool {
        let is_next = text
            .encode_utf16()
            .enumerate()
            .all(|(place, letter)| self.rest().get(place) == Some(&letter));
        if is_next {
            self.at += text.len();
        }
        is_next
    }

    /// Up to the end, or to the parenthesis that closes the group.
    fn alternatives(&mut self) -> Option<()> {
        while let Some(&letter) = self.rest().first() {
            if letter == unit(')') {
                break;
            }
            if letter == unit('|') {
                self.at += 1;
                continue;
            }
            let can_repeat = self.part()?;
            if self.quantifier()? && !can_repeat {
                return None;
            }
        }
        Some(())
    }

    /// A letter, a class, a group or a place; tells whether it can repeat.
    fn part(&mut self) -> Option<bool> {
        for place in ["\\b", "\\B", "^", "$"] {
            if self.takes(place) {
                return Some(false);
            }
        }
        if self.takes("\\") {
            // Nothing after it is wrong; anything else is a letter or a kind of them.
            self.rest().first()?;
            self.at += 1;
            return Some(true);
        }
        if self.takes("[") {
            self.class()?;
            return Some(true);
        }
        if self.takes("(") {
            let can_repeat = self.start_of_group()?;
            self.alternatives()?;
            return self.takes(")").then_some(can_repeat);
        }
        let is_quantifier = ["*", "+", "?"].iter().any(|sign| self.takes(sign));
        if is_quantifier || Braces::at(self.rest()).is_some() {
            return None;
        }
        self.at += 1;
        Some(true)
    }

    /// What a group says of itself. One that looks behind can't repeat.
    fn start_of_group(&mut self) -> Option<bool> {
        if self.takes("?=") || self.takes("?!") || self.takes("?:") {
            return Some(true);
        }
        if self.takes("?<=") || self.takes("?<!") {
            return Some(false);
        }
        if self.takes("?<") {
            let end = self.rest().iter().position(|letter| *letter == unit('>'))?;
            let name = &self.rest()[..end];
            let written = String::from_utf16(name).ok()?;
            let mut letters = written.chars();
            let is_start = |letter: char| letter.is_alphabetic() || matches!(letter, '_' | '$');
            let is_name = letters.next().is_some_and(is_start)
                && letters.all(|letter| is_start(letter) || letter.is_numeric());
            if !is_name || self.names.contains(&name) {
                return None;
            }
            self.names.push(name);
            self.at += end + 1;
            return Some(true);
        }
        (self.rest().first() != Some(&unit('?'))).then_some(true)
    }

    /// Whether one was there.
    fn quantifier(&mut self) -> Option<bool> {
        if !(self.takes("*") || self.takes("+") || self.takes("?")) {
            let Some(braces) = Braces::at(self.rest()) else {
                return Some(false);
            };
            if !braces.is_in_order {
                return None;
            }
            self.at += braces.length;
        }
        self.takes("?");
        Some(true)
    }

    /// Up to the bracket that closes it. A range goes from the lower letter to the higher.
    fn class(&mut self) -> Option<()> {
        self.takes("^");
        loop {
            if self.takes("]") {
                return Some(());
            }
            let first = self.class_letter()?;
            let is_range = self.rest().first() == Some(&unit('-'))
                && self
                    .rest()
                    .get(1)
                    .is_some_and(|letter| *letter != unit(']'));
            if is_range {
                self.at += 1;
                let last = self.class_letter()?;
                if let (Some(first), Some(last)) = (first, last)
                    && first > last
                {
                    return None;
                }
            }
        }
    }

    /// The number of a letter of a class, `None` inside for a kind of letters.
    fn class_letter(&mut self) -> Option<Option<u16>> {
        let letter = *self.rest().first()?;
        self.at += 1;
        if letter != unit('\\') {
            return Some(Some(letter));
        }
        let escaped = *self.rest().first()?;
        self.at += 1;
        let known = match char::from_u32(u32::from(escaped)) {
            Some('d' | 'D' | 's' | 'S' | 'w' | 'W') => return Some(None),
            Some('b') => 8,
            Some('t') => 9,
            Some('n') => 10,
            Some('v') => 11,
            Some('f') => 12,
            Some('r') => 13,
            Some('x') => self.digits(16, 2, 2).unwrap_or(escaped),
            Some('u') => self.digits(16, 4, 4).unwrap_or(escaped),
            Some('0'..='7') => {
                self.at -= 1;
                let most = if escaped <= unit('3') { 3 } else { 2 };
                self.digits(8, 1, most).unwrap_or(escaped)
            }
            Some('c') => match self
                .rest()
                .first()
                .and_then(|next| u8::try_from(*next).ok())
            {
                Some(next) if next.is_ascii_alphanumeric() || next == b'_' => {
                    self.at += 1;
                    u16::from(next % 32)
                }
                // The backslash then stands for itself.
                _ => {
                    self.at -= 1;
                    unit('\\')
                }
            },
            _ => escaped,
        };
        Some(Some(known))
    }

    /// The number written with `least` to `most` digits; nothing is read without them.
    fn digits(&mut self, base: u32, least: usize, most: usize) -> Option<u16> {
        let digits = self.rest().iter().take(most).map_while(|letter| {
            let letter = char::from_u32(u32::from(*letter))?;
            letter.to_digit(base)
        });
        let digits: Vec<u32> = digits.collect();
        if digits.len() < least {
            return None;
        }
        self.at += digits.len();
        let number = digits.iter().fold(0, |number, digit| number * base + digit);
        u16::try_from(number).ok()
    }
}
