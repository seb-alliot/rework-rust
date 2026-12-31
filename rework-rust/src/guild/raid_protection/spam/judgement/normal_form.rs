//! The text of a message without what spammers change from one to the next, and what its
//! links and its letters say.
// Bot: spam/normalize.ts.
use runique::{
    prelude::{HashSet, LazyLock, Regex},
    regex::Captures,
    translation::Lang,
};
use unicode_normalization::UnicodeNormalization;

use base_writing::sent_values::{cut_text, length};
use guild_moderation::bot_texts::said;

/// In UTF-16 units: a shorter word isn't looked at.
const SHORTEST_WORD: usize = 4;
const LONGEST_WORD_SHOWN: usize = 24;

// `(?i-u:…)`: without the accented letters `(?i)` alone would take for plain ones.

/// The spaces are those of JavaScript: U+FEFF is one, U+0085 isn't.
static LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i-u:https?)://[\S\x{85}&&[^\x{FEFF}]]+"));
/// Mentions, emojis of a server and dates.
static NAMED_BY_DISCORD: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?-u:<(?:@[!&]?\d+|#\d+|a?:\w+:\d+|t:\d+(?::[tTdDfFR])?)>)"));
static INVITATION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i-u:(?:discord(?:app)?\.com/invite|discord\.gg|discord\.me|dsc\.gg)/[\w-])")
});
static GIF_SITE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"^(?i-u:https?://(?:[\w-]+\.)?(?:tenor\.com|giphy\.com|klipy\.com)/)")
});
static GIF_FILE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?i-u:https?)://.+(?i-u:\.gif)(?:[?#].*)?$"));
static NOT_COMPARED: LazyLock<Regex> = LazyLock::new(|| pattern(r"[^\p{L}\p{N}:.]+"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the anti-spam are valid")
}

/// What two messages are compared by: no accents, no invisible letters nor lookalikes, no
/// mentions, and only the site of each link.
pub fn normal_form(text: &str) -> String {
    let visible: String = text.chars().filter(|one| !is_invisible(*one)).collect();
    let unnamed = NAMED_BY_DISCORD.replace_all(&visible, " ");
    let linked = LINK.replace_all(&unnamed, |link: &Captures<'_>| {
        let address = link[0].split_once("://").map_or("", |(_, address)| address);
        match address.split(['/', '?', '#']).next() {
            Some(site) if !site.is_empty() => format!(" url:{} ", site.to_lowercase()),
            _ => " url ".to_string(),
        }
    });
    let linked: &str = &linked;
    let plain = linked.nfkd().filter(|one| !is_accent(*one));
    let plain = plain.collect::<String>().to_lowercase();
    let latin: String = plain.chars().map(as_latin).collect();
    NOT_COMPARED.replace_all(&latin, " ").trim().to_string()
}

pub fn has_link(text: &str) -> bool {
    LINK.is_match(text)
}

/// Two parts of the same page are one link.
pub fn has_several_links(text: &str) -> bool {
    let links = LINK.find_iter(text).map(|link| {
        let link = link.as_str();
        let link = link.trim_end_matches([')', ']', '.', ',', ';', '!', '?']);
        let page = link.split_once('#').map_or(link, |(page, _)| page);
        page.to_lowercase()
    });
    links.collect::<HashSet<String>>().len() >= 2
}

pub fn has_invitation(text: &str) -> bool {
    INVITATION.is_match(text)
}

/// Whether the message is only a GIF, as those chosen in Discord: several in a row aren't a
/// repetition.
pub fn is_only_a_gif(text: &str) -> bool {
    let text = text.trim_matches(is_space);
    !text.contains(is_space) && (GIF_SITE.is_match(text) || GIF_FILE.is_match(text))
}

/// Why the text looks written to escape the filters: invisible letters, or several alphabets
/// in a single word. A text all in Greek or in Cyrillic is fine.
pub fn disguise_of(text: &str, lang: Lang) -> Option<String> {
    if text.contains(is_invisible) {
        return Some(said(lang, "x8_spam_obfus_invisible", &[]));
    }
    let mut words = text.split(is_space);
    let mixed = words.find(|word| length(word) >= SHORTEST_WORD && mixes_alphabets(word))?;
    let word = cut_text(mixed, LONGEST_WORD_SHOWN);
    Some(said(lang, "x8_spam_obfus_mixed", &[("word", word)]))
}

fn mixes_alphabets(word: &str) -> bool {
    let has = |is_one: fn(char) -> bool| usize::from(word.contains(is_one));
    let latin = has(|one| one.is_ascii_alphabetic());
    let cyrillic = has(|one| ('\u{400}'..='\u{4ff}').contains(&one));
    let greek = has(|one| ('\u{370}'..='\u{3ff}').contains(&one));
    latin + cyrillic + greek > 1
}

/// As JavaScript counts them.
fn is_space(letter: char) -> bool {
    letter == '\u{feff}' || letter.is_whitespace() && letter != '\u{85}'
}

fn is_accent(letter: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&letter)
}

fn is_invisible(letter: char) -> bool {
    matches!(
        letter,
        '\u{ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{feff}'
    )
}

/// The Latin letter a Cyrillic, a Greek or a phonetic one is drawn like.
fn as_latin(letter: char) -> char {
    match letter {
        '\u{430}' | '\u{3b1}' => 'a',
        '\u{432}' | '\u{3b2}' => 'b',
        '\u{441}' => 'c',
        '\u{501}' => 'd',
        '\u{435}' | '\u{3b5}' => 'e',
        '\u{261}' => 'g',
        '\u{43d}' => 'h',
        '\u{456}' | '\u{3b9}' | '\u{26a}' => 'i',
        '\u{458}' => 'j',
        '\u{43a}' | '\u{3ba}' => 'k',
        '\u{29f}' => 'l',
        '\u{43c}' => 'm',
        '\u{43e}' | '\u{3bf}' => 'o',
        '\u{440}' | '\u{3c1}' => 'p',
        '\u{455}' => 's',
        '\u{442}' | '\u{3c4}' => 't',
        '\u{3c5}' => 'u',
        '\u{3bd}' | '\u{475}' => 'v',
        '\u{461}' => 'w',
        '\u{445}' | '\u{3c7}' => 'x',
        '\u{443}' => 'y',
        other => other,
    }
}
