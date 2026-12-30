//! A pattern of JavaScript written for the engine of Rust.
use std::{iter::Peekable, str::Chars};

const ANY: &str = "(?s:.)";
const NOTHING: &str = "[a&&b]";
const ANY_ON_THE_LINE: &str = r"[^\n\r\x{2028}\x{2029}]";

pub(super) const WORD_EDGE: &str = r"(?-u:\b)";
pub(super) const NO_WORD_EDGE: &str = r"(?-u:\B)";

/// What `pattern` becomes, and whether it looks around.
pub(super) struct Translated {
    pub written: String,
    pub looks_around: bool,
}

/// `None` for what has no equal here.
pub(super) fn translated(pattern: &str) -> Option<Translated> {
    let mut translation = Translation {
        rest: pattern.chars().peekable(),
        written: String::with_capacity(pattern.len()),
        looks_around: false,
        open_groups: Vec::new(),
    };
    translation.whole()?;
    Some(Translated {
        written: translation.written,
        looks_around: translation.looks_around,
    })
}

struct Translation<'a> {
    rest: Peekable<Chars<'a>>,
    written: String,
    looks_around: bool,
    /// The groups still open: where one that looks ahead starts, `None` for another.
    open_groups: Vec<Option<usize>>,
}

/// What stands for one character.
enum Sign {
    Letter(char),
    /// Any of a kind, as a class.
    Kind(&'static str),
}

impl Translation<'_> {
    /// `None` for what has no equal here.
    fn whole(&mut self) -> Option<()> {
        while let Some(sign) = self.rest.next() {
            match sign {
                '\\' if self.takes("b") => self.written.push_str(WORD_EDGE),
                '\\' if self.takes("B") => self.written.push_str(NO_WORD_EDGE),
                '\\' => {
                    let sign = self.escaped()?;
                    self.put(&sign);
                }
                '[' => self.class()?,
                '(' => self.start_of_group()?,
                '.' => self.written.push_str(ANY_ON_THE_LINE),
                '{' => self.braces(),
                ')' => self.end_of_group(),
                '|' | '^' | '$' | '*' | '+' | '?' => self.written.push(sign),
                letter => self.put(&Sign::Letter(letter)),
            }
        }
        Some(())
    }

    /// Whether `text` comes next; it is then passed.
    fn takes(&mut self, text: &str) -> bool {
        let mut ahead = self.rest.clone();
        let is_next = text.chars().all(|letter| ahead.next() == Some(letter));
        if is_next {
            self.rest = ahead;
        }
        is_next
    }

    fn put(&mut self, sign: &Sign) {
        match sign {
            Sign::Letter(letter) if letter.is_alphanumeric() => self.written.push(*letter),
            // By its number: no sign then keeps a meaning.
            Sign::Letter(letter) => {
                let number = u32::from(*letter);
                self.written.push_str(&format!(r"\x{{{number:X}}}"));
            }
            Sign::Kind(class) => self.written.push_str(class),
        }
    }

    /// The names of the groups are left out: they are only asked for by their numbers.
    fn start_of_group(&mut self) -> Option<()> {
        let looks_around = ["?=", "?!", "?<=", "?<!"];
        if let Some(start) = looks_around.iter().find(|start| self.takes(start)) {
            self.looks_around = true;
            let looks_ahead = matches!(*start, "?=" | "?!");
            self.open_groups
                .push(looks_ahead.then_some(self.written.len()));
            self.written.push('(');
            self.written.push_str(start);
            return Some(());
        }
        if self.takes("?<") {
            self.rest.by_ref().find(|letter| *letter == '>')?;
        }
        self.open_groups.push(None);
        self.written.push('(');
        if self.takes("?:") {
            self.written.push_str("?:");
        }
        Some(())
    }

    /// JavaScript lets a look ahead repeat, this engine doesn't. Once or more is the look
    /// itself; when it may be absent, it asks for nothing.
    fn end_of_group(&mut self) {
        self.written.push(')');
        let Some(start) = self.open_groups.pop().flatten() else {
            return;
        };
        let may_be_absent = if self.takes("?") || self.takes("*") {
            true
        } else if self.takes("+") {
            false
        } else if self.rest.peek() == Some(&'{')
            && let Some(inside) = self.count_after("{")
        {
            let least = inside.split(',').next().unwrap_or_default();
            least.bytes().all(|digit| digit == b'0')
        } else {
            return;
        };
        self.takes("?");
        if may_be_absent {
            // The groups it holds are never found, but the next ones keep their numbers.
            let inside = &self.written[start..];
            let groups = inside.matches('(').count() - inside.matches("(?").count();
            self.written.truncate(start);
            self.written.push_str("(?:)");
            self.written
                .push_str(&format!("({NOTHING})?").repeat(groups));
        }
    }

    /// `{2}`, `{2,}` or `{2,5}`; a brace alone is a letter.
    fn braces(&mut self) {
        match self.count_after("") {
            Some(inside) => self.written.push_str(&format!("{{{inside}}}")),
            None => self.put(&Sign::Letter('{')),
        }
    }

    /// What the braces of a count hold, `start` being what comes before it; it is then
    /// passed.
    fn count_after(&mut self, start: &str) -> Option<String> {
        let ahead = self.rest.clone().skip(start.len());
        let inside: String = ahead.take_while(|letter| *letter != '}').collect();
        let (least, most) = inside.split_once(',').unwrap_or((inside.as_str(), ""));
        let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        let is_count = !least.is_empty() && is_number(least) && is_number(most);
        (is_count && self.takes(&format!("{start}{inside}}}"))).then_some(inside)
    }

    /// Up to the bracket that closes it.
    fn class(&mut self) -> Option<()> {
        let is_negated = self.takes("^");
        if self.takes("]") {
            self.written
                .push_str(if is_negated { ANY } else { NOTHING });
            return Some(());
        }
        self.written.push_str(if is_negated { "[^" } else { "[" });
        while !self.takes("]") {
            let first = self.class_sign()?;
            self.put(&first);
            let mut ahead = self.rest.clone();
            if ahead.next() != Some('-') || ahead.next().is_none_or(|next| next == ']') {
                continue;
            }
            self.rest.next();
            let last = self.class_sign()?;
            // Beside a kind of letters, the dash is one more letter.
            if matches!((&first, &last), (Sign::Letter(_), Sign::Letter(_))) {
                self.written.push('-');
            } else {
                self.put(&Sign::Letter('-'));
            }
            self.put(&last);
        }
        self.written.push(']');
        Some(())
    }

    fn class_sign(&mut self) -> Option<Sign> {
        match self.rest.next()? {
            '\\' if self.takes("b") => Some(Sign::Letter('\u{8}')),
            '\\' => self.escaped(),
            letter => Some(Sign::Letter(letter)),
        }
    }

    /// What follows a backslash. One before a letter without a meaning is left out.
    fn escaped(&mut self) -> Option<Sign> {
        let letter = match self.rest.next()? {
            'd' => return Some(Sign::Kind("[0-9]")),
            'D' => return Some(Sign::Kind("[^0-9]")),
            'w' => return Some(Sign::Kind("[0-9A-Za-z_]")),
            'W' => return Some(Sign::Kind("[^0-9A-Za-z_]")),
            's' => return Some(Sign::Kind(r"[\s\x{FEFF}&&[^\x{85}]]")),
            'S' => return Some(Sign::Kind(r"[\S\x{85}&&[^\x{FEFF}]]")),
            't' => '\t',
            'n' => '\n',
            'v' => '\u{b}',
            'f' => '\u{c}',
            'r' => '\r',
            '0' => self.octal(),
            'x' => self.number(2).map_or(Some('x'), char::from_u32)?,
            'u' => self.unicode()?,
            'c' => self.control(),
            letter => letter,
        };
        Some(Sign::Letter(letter))
    }

    /// Exactly `length` hexadecimal digits; nothing is passed without them.
    fn number(&mut self, length: usize) -> Option<u32> {
        let ahead = self.rest.clone().take(length);
        let digits: String = ahead.take_while(char::is_ascii_hexdigit).collect();
        if digits.len() < length {
            return None;
        }
        self.takes(&digits);
        u32::from_str_radix(&digits, 16).ok()
    }

    /// `\u00e9`, or the two halves of an emoji; `None` for a half alone.
    fn unicode(&mut self) -> Option<char> {
        let Some(first) = self.number(4) else {
            return Some('u');
        };
        if !(0xD800..0xDC00).contains(&first) {
            return char::from_u32(first);
        }
        if !self.takes("\\u") {
            return None;
        }
        let second = self.number(4)?.checked_sub(0xDC00)?;
        char::from_u32(0x10000 + ((first - 0xD800) << 10) + second).filter(|_| second < 0x400)
    }

    /// `\0`, with the two digits that may follow.
    fn octal(&mut self) -> char {
        let mut number = 0;
        for _ in 0..2 {
            let Some(digit) = self.rest.peek().and_then(|next| next.to_digit(8)) else {
                break;
            };
            number = number * 8 + digit as u8;
            self.rest.next();
        }
        char::from(number)
    }

    /// `\cJ`; without a letter after it, the backslash stands for itself.
    fn control(&mut self) -> char {
        match self.rest.next_if(char::is_ascii_alphabetic) {
            Some(letter) => char::from(letter as u8 % 32),
            None => {
                // The `c` is read again, as a letter.
                self.written.push_str(r"\x{5C}");
                'c'
            }
        }
    }
}
