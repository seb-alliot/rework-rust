//! The domains drawn like those of a brand: letters of other alphabets, `rn` for `m`, a letter
//! too many, or the brand with a bait beside it.
// Bot: phishingFeedService.ts, `detectLookalikeDomain`.
use runique::prelude::LazyLock;
use unicode_normalization::UnicodeNormalization;

use super::{
    domains::{OFFICIAL, kept_as},
    punycode::readable,
};

/// The brands the scams of Discord copy.
const BRANDS: [&str; 9] = [
    "discord",
    "discordapp",
    "discordgift",
    "steamcommunity",
    "steampowered",
    "steam",
    "roblox",
    "epicgames",
    "metamask",
];
/// Beside a brand, they give the scam away.
const BAITS: [&str; 18] = [
    "nitro", "gift", "airdrop", "claim", "free", "drop", "giveaway", "promo", "reward", "wallet",
    "trade", "skin", "boost", "verify", "login", "auth", "steam", "partner",
];
/// A shorter name is one letter away from too many words.
const SHORTEST_LABEL: usize = 4;
const SHORTEST_MISTYPED: usize = 7;

/// Each brand, and what it looks like.
static DRAWN_BRANDS: LazyLock<Vec<(&'static str, String)>> = LazyLock::new(|| {
    let brands = BRANDS.into_iter();
    brands.map(|brand| (brand, drawn(brand))).collect()
});

/// The brand `host` copies. The host is in ASCII, and isn't an official one.
pub(super) fn copied_brand(host: &str) -> Option<&'static str> {
    // `discordapp.com.evil.xyz`
    let copied = OFFICIAL.iter().find(|official| {
        let starts = |(at, _): (usize, &str)| {
            (at == 0 || host[..at].ends_with('.')) && host[at + official.len()..].starts_with('.')
        };
        host.match_indices(**official).any(starts)
    });
    if let Some(official) = copied {
        return official.split('.').next();
    }

    let domain = kept_as(host);
    let label = domain.split('.').next().unwrap_or_default();
    if label.len() < SHORTEST_LABEL {
        return None;
    }
    let read = readable(label).replace('-', "");
    let shape = drawn(&read);
    let has_bait = |text: &str| BAITS.iter().any(|bait| text.contains(bait));
    let is_bait = has_bait(label) || has_bait(&shape);
    let parts: Vec<String> = label
        .split('-')
        .map(|part| drawn(&readable(part)))
        .collect();

    let copied = DRAWN_BRANDS.iter().find(|(brand, brand_shape)| {
        let is_long = brand.len() >= SHORTEST_MISTYPED;
        let is_part = |part: &String| {
            part == brand_shape || (is_long && slips_between(part, brand_shape) <= 1)
        };
        shape == *brand_shape
            || (is_long
                && (slips_between(&read, brand) == 1 || slips_between(&shape, brand_shape) == 1))
            || (is_bait && (parts.iter().any(is_part) || shape.contains(brand_shape)))
    });
    copied.map(|(brand, _)| *brand)
}

/// What a label looks like at a glance.
fn drawn(label: &str) -> String {
    let is_accent = |letter: &char| ('\u{300}'..='\u{36F}').contains(letter);
    let letters = label.nfkd().filter(|letter| !is_accent(letter));
    let plain: String = letters.map(as_latin).collect();
    let plain = plain
        .replace("rn", "m")
        .replace("vv", "w")
        .replace("cl", "d");
    let same = |letter| match letter {
        '0' => 'o',
        '1' | 'l' => 'i',
        '3' => 'e',
        '4' => 'a',
        '5' => 's',
        letter => letter,
    };
    plain.chars().map(same).collect()
}

/// The Latin letter a Cyrillic, a Greek or a phonetic one is drawn like.
fn as_latin(letter: char) -> char {
    match letter {
        '\u{430}' | '\u{3B1}' | '\u{251}' => 'a',
        '\u{432}' | '\u{3B2}' => 'b',
        '\u{441}' => 'c',
        '\u{501}' => 'd',
        '\u{435}' | '\u{3B5}' => 'e',
        '\u{261}' => 'g',
        '\u{43D}' => 'h',
        '\u{456}' | '\u{457}' | '\u{3B9}' | '\u{26A}' | '\u{269}' => 'i',
        '\u{458}' => 'j',
        '\u{43A}' | '\u{3BA}' => 'k',
        '\u{4CF}' | '\u{29F}' => 'l',
        '\u{43C}' => 'm',
        '\u{43E}' | '\u{3BF}' => 'o',
        '\u{440}' | '\u{3C1}' => 'p',
        '\u{51B}' => 'q',
        '\u{455}' => 's',
        '\u{442}' | '\u{3C4}' => 't',
        '\u{3C5}' | '\u{1D1C}' => 'u',
        '\u{475}' | '\u{3BD}' => 'v',
        '\u{461}' | '\u{51D}' | '\u{3C9}' => 'w',
        '\u{445}' | '\u{3C7}' => 'x',
        '\u{443}' => 'y',
        '\u{1D22}' => 'z',
        letter => letter,
    }
}

/// How many letters were added, forgotten, changed or swapped with the next from one word to
/// the other; [`usize::MAX`] for words too different to compare.
fn slips_between(one: &str, other: &str) -> usize {
    let one: Vec<char> = one.chars().collect();
    let other: Vec<char> = other.chars().collect();
    if one.len().abs_diff(other.len()) > 2 {
        return usize::MAX;
    }
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=other.len()).collect();
    for (i, letter) in one.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, wanted) in other.iter().enumerate() {
            let changed = last[j] + usize::from(letter != wanted);
            let mut least = changed.min(last[j + 1] + 1).min(row[j] + 1);
            if i > 0 && j > 0 && *letter == other[j - 1] && one[i - 1] == *wanted {
                least = least.min(before[j - 1] + 1);
            }
            row.push(least);
        }
        before = last;
        last = row;
    }
    last[other.len()]
}
