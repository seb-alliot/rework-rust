//! What the games make of the words written, without Discord nor the database.
// Bot: funRules.ts.
use std::sync::LazyLock;

use runique::{prelude::Regex, translation::Lang};

use base_writing::{format::without_accents, sent_values::length};

const LONGEST_CHAINED: usize = 40;
const LONGEST_OF_STORY: usize = 50;
const SHORTEST_STORY: usize = 5;
/// A message stops at 4000 letters, the authors included.
const LONGEST_STORY: usize = 3000;

/// What is said around the game, and isn't a move.
const CHATTER: [&str; 13] = [
    "ok", "okay", "lol", "oui", "non", "ouais", "yes", "no", "bah", "ben", "euh", "hein", "oups",
];

static LAUGHTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(?:ha|ah|he|eh|hi){2,}h?$").expect("the pattern is valid"));

/// `text` in lower case, without accents nor ligatures: a word may follow « o » with « œuvre ».
fn plain(text: &str) -> String {
    without_accents(text).replace('œ', "oe").replace('æ', "ae")
}

/// The form two answers are compared in, whatever their alphabet.
pub fn comparable(answer: &str) -> String {
    let mut kept = plain(answer);
    kept.retain(|letter| letter == ' ' || letter.is_alphanumeric());
    let words: Vec<&str> = kept.split(' ').filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

/// The form a word of the chain is compared in; `None` for what is said around it.
pub fn chained(text: &str) -> Option<String> {
    let is_latin = |letter: char| {
        letter.is_ascii_alphabetic()
            || matches!(letter, 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ' | 'œ' | 'Œ')
    };
    // A dash at the end would be the letter the next word must start with.
    let is_word = length(text) <= LONGEST_CHAINED
        && text.chars().count() > 1
        && text.chars().all(|letter| letter == '-' || is_latin(letter))
        && !text.starts_with('-')
        && !text.ends_with('-');
    let word = is_word.then(|| plain(text))?;
    // Without a vowel, it is an abbreviation (« mdr »).
    let is_played = word.contains(['a', 'e', 'i', 'o', 'u', 'y'])
        && !CHATTER.contains(&word.as_str())
        && !LAUGHTER.is_match(&word);
    is_played.then_some(word)
}

/// The letter the word after `last` starts with.
pub fn letter_after(last: Option<&str>) -> Option<char> {
    plain(last?).chars().last()
}

pub fn is_of_story(text: &str) -> bool {
    length(text) <= LONGEST_OF_STORY && !text.contains(char::is_whitespace)
}

pub fn count_words(text: &str) -> usize {
    let words = text.split_whitespace();
    words
        .filter(|word| word.contains(char::is_alphanumeric))
        .count()
}

/// The story with a word more, and whether it ends there: at a full stop, once it has a
/// few words.
pub fn continued(story: &str, word: &str) -> (String, bool) {
    let is_glued = story.is_empty() || word.chars().all(|sign| matches!(sign, '.' | ',' | '…'));
    let space = if is_glued { "" } else { " " };
    let story = format!("{story}{space}{word}");
    let has_full_stop = story
        .strip_suffix('.')
        .is_some_and(|before| !before.ends_with('.'));
    let is_over =
        has_full_stop && count_words(&story) >= SHORTEST_STORY || length(&story) >= LONGEST_STORY;
    (story, is_over)
}

/// Those forbidden, each language with its own: « no » is said in French (« no stress »).
static YES_OR_NO: LazyLock<[fancy_regex::Regex; 2]> = LazyLock::new(|| {
    [
        "oui+|ouais+|ouaip|non+|nan+|nope|yes+|yep",
        "yes+|yeah+|yep|yup|no+|nope|nah+|oui+|non",
    ]
    .map(|words| {
        // Whole words, alone: « non-stop » is allowed.
        let whole = format!(r"(?i)(?<![\p{{L}}\p{{N}}])(?:{words})(?![\p{{L}}\p{{N}}]|-\p{{L}})");
        fancy_regex::Regex::new(&whole).expect("the pattern is valid")
    })
});

pub fn says_yes_or_no(text: &str, lang: Lang) -> bool {
    let [french, english] = &*YES_OR_NO;
    let forbidden = if lang == Lang::Fr { french } else { english };
    forbidden.is_match(text).unwrap_or(false)
}

/// The first letter of each word, the others hidden: « l• r•• » for « le roi ».
pub fn hint(answer: &str) -> String {
    let hidden = |word: &str| -> String {
        let letters = word.chars().enumerate();
        letters
            .map(|(place, letter)| match place {
                0 => letter,
                _ if letter.is_alphanumeric() => '•',
                _ => letter,
            })
            .collect()
    };
    let words: Vec<String> = answer.split_whitespace().map(hidden).collect();
    words.join(" ")
}
