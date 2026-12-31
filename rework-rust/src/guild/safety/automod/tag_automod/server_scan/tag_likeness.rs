//! Whether a server tag is the one a rule or a list of Kotbo's is about, even written
//! with letters that only look like it.
// Bot: tagRules.ts, `tagSkeleton`, `patternMatches`, `matchPresetTag`.
use runique::prelude::*;
use unicode_normalization::UnicodeNormalization;

use base_writing::sent_values::Filled;
use entities_protection::tag_automod_rule::Model as Rule;

/// The lists of tags Kotbo keeps, by what they stand for.
const KEPT_LISTS: [(&str, &[&str]); 4] = [
    (
        "HATE",
        &["1488", "14", "88", "HH", "SS", "KKK", "AKIA", "WPWW"],
    ),
    ("ANTISEMITISM", &["ZOG", "JQ", "6MWE"]),
    ("EXTREMISM", &["ISIS", "ISIL", "AWD", "NSM", "NRM"]),
    (
        "POLITICS",
        &[
            "RN", "LFI", "PS", "LR", "EELV", "PCF", "REC", "NPA", "MAGA", "GOP",
        ],
    ),
];

/// What a rule aims at.
pub enum Aim {
    Server(String),
    Exact(String),
    Containing(String),
    Regex(Regex),
}

impl Aim {
    /// `None` for a rule that can't touch anyone, and for a regular expression this
    /// engine doesn't read.
    pub(super) fn of(rule: &Rule) -> Option<Self> {
        match rule.target_type.as_str() {
            "SERVER" => rule.target_guild_id.clone().map(Self::Server),
            "TEXT" => {
                let pattern = rule.pattern.filled()?;
                let aim = Self::at_text(pattern, &rule.match_mode);
                if aim.is_none() {
                    tracing::warn!(rule_id = %rule.id, "expression régulière d'une règle de tag illisible");
                }
                aim
            }
            _ => None,
        }
    }

    pub fn at_text(pattern: &str, mode: &str) -> Option<Self> {
        match mode {
            "REGEX" => Regex::new(&format!("(?i){pattern}")).ok().map(Self::Regex),
            "CONTAINS" => Some(Self::Containing(pattern.to_string())),
            _ => Some(Self::Exact(pattern.to_string())),
        }
    }

    pub(super) fn touches(&self, server_id: &str, tag: &str) -> bool {
        match self {
            Self::Server(aimed_at) => aimed_at == server_id,
            Self::Exact(text) => is_same(text, tag),
            Self::Containing(text) => {
                tag.to_lowercase().contains(&text.to_lowercase())
                    || skeleton(tag).contains(&skeleton(text))
            }
            Self::Regex(regex) => regex.is_match(tag),
        }
    }
}

fn is_same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase() || looks_like(one, other)
}

/// Whether both read alike, once lookalike letters are the same.
pub(super) fn looks_like(one: &str, other: &str) -> bool {
    let read = skeleton(one);
    !read.is_empty() && read == skeleton(other)
}

/// Whether the tag is in one of the lists `followed`, but for those `excluded`. A code
/// with a digit only counts as it is written.
pub(super) fn is_in_kept_lists(tag: &str, followed: &[String], excluded: &[String]) -> bool {
    let shown = tag.trim().to_uppercase();
    let is_excluded = |entry: &str| excluded.iter().any(|tag| tag.to_uppercase() == entry);
    if shown.is_empty() || is_excluded(&shown) {
        return false;
    }
    KEPT_LISTS
        .iter()
        .filter(|(category, _)| followed.iter().any(|one| one == category))
        .flat_map(|(_, entries)| *entries)
        .filter(|entry| !is_excluded(entry))
        .any(|entry| {
            if entry.contains(|letter: char| letter.is_ascii_digit()) {
                shown == **entry
            } else {
                is_same(entry, tag)
            }
        })
}

/// A tag as it reads: no accent, no capital, lookalikes brought back to Latin letters.
fn skeleton(text: &str) -> String {
    let is_accent = |letter: &char| ('\u{300}'..='\u{36f}').contains(letter);
    text.nfkd()
        .filter(|letter| !is_accent(letter))
        .flat_map(char::to_lowercase)
        .map(latin)
        .map(|letter| if letter == 'i' { 'l' } else { letter })
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

fn latin(letter: char) -> char {
    match letter {
        '0' | 'о' | 'ο' => 'o',
        '1' | '|' => 'l',
        '3' | 'е' | 'ё' | 'ε' => 'e',
        '4' | '@' | 'а' | 'α' => 'a',
        '5' | '$' | 'ѕ' => 's',
        '7' | 'т' | 'τ' => 't',
        '8' | 'в' | 'β' => 'b',
        '9' | 'ɡ' => 'g',
        '!' | 'і' | 'ι' => 'i',
        'к' | 'κ' => 'k',
        'м' => 'm',
        'н' => 'h',
        'р' | 'ρ' => 'p',
        'с' => 'c',
        'у' => 'y',
        'х' => 'x',
        'ј' => 'j',
        'ԁ' => 'd',
        'ν' => 'v',
        other => other,
    }
}
