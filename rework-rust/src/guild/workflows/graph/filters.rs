//! What the trigger of a graph listens to, read before anything runs: a condition would run
//! the automation, and record it, at each message of the server.
//!
//! A setting left from another trigger filters nothing: only those its kind offers count.
use runique::prelude::{LazyLock, Regex, serde_json::Value};
use unicode_normalization::UnicodeNormalization;

use super::{
    Graph,
    catalog::{self, DaysSince, LONGEST_BUTTON_KEY, MOST_MEMBER_DAYS, Setting},
};
use base_writing::{format::strings_in, sent_values::number};

static MESSAGE_IDS: LazyLock<Regex> = LazyLock::new(|| pattern("[0-9]{17,20}"));
/// `<:kekw:123>`, wherever it is.
static CUSTOM_EMOJIS: LazyLock<Regex> = LazyLock::new(|| pattern("<a?:[0-9A-Za-z_]+:[0-9]+>"));
/// The same alone, or `:kekw:`.
static NAMED_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    pattern("^(?:<a?:(?<custom>[0-9A-Za-z_]+):[0-9]+>|:(?<typed>[0-9A-Za-z_]+):)$")
});
/// A name typed with or without its colons.
static TYPED_NAME: LazyLock<Regex> = LazyLock::new(|| pattern("^:?([0-9A-Za-z_]+):?$"));
/// One letter as a reader sees it: a flag, emojis joined in one, or any letter, each with
/// the signs that change it.
static SEEN_LETTERS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?s)(?:\p{Regional_Indicator}{2}",
        r"|\p{Extended_Pictographic}(?:\p{gcb=Extend}*\x{200D}\p{Extended_Pictographic})*",
        r"|.)[\p{gcb=Extend}\p{gcb=SpacingMark}\x{200D}]*",
    ))
});

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the pattern is valid")
}

/// The setting `key` of the trigger, with what its kind says of it.
fn set_in_trigger<'a>(graph: &'a Graph, key: &str) -> Option<(&'a Value, &'static Setting)> {
    let trigger = graph.trigger()?;
    let offered = catalog::node(&trigger.kind)?.setting(key)?;
    Some((trigger.setting(key), offered))
}

fn ids_in(graph: &Graph, key: &str) -> Vec<String> {
    let set = set_in_trigger(graph, key).map(|(set, _)| set);
    let ids = set.into_iter().flat_map(strings_in);
    ids.filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

fn text_in<'a>(graph: &'a Graph, key: &str) -> &'a str {
    let set = set_in_trigger(graph, key);
    set.and_then(|(set, _)| set.as_str()).unwrap_or_default()
}

/// The channels and categories listened to, all of them when empty: so do the others.
pub fn channels_of(graph: &Graph) -> Vec<String> {
    ids_in(graph, "channelIds")
}

pub fn roles_of(graph: &Graph) -> Vec<String> {
    ids_in(graph, "roleIds")
}

/// A link names the server and the channel too: the message comes last.
pub fn messages_of(graph: &Graph) -> Vec<String> {
    let ids = words_of(text_in(graph, "messages"))
        .filter_map(|word| MESSAGE_IDS.find_iter(word).last())
        .map(|id| id.as_str().to_string());
    once_each(ids)
}

/// Emojis as [`emoji_name`] gives them, even those pasted without a space between them.
pub fn emojis_of(graph: &Graph) -> Vec<String> {
    let spaced = CUSTOM_EMOJIS.replace_all(text_in(graph, "emojis"), " $0 ");
    let mut emojis = Vec::new();
    for word in words_of(&spaced) {
        if let Some(name) = TYPED_NAME.captures(word) {
            emojis.push(name[1].to_string());
        } else if NAMED_EMOJI.is_match(word) {
            emojis.push(emoji_name(word));
        } else {
            let letters = SEEN_LETTERS.find_iter(word);
            emojis.extend(letters.map(|letter| emoji_name(letter.as_str())));
        }
    }
    once_each(emojis.into_iter().filter(|emoji| !emoji.is_empty()))
}

pub fn buttons_of(graph: &Graph) -> Vec<String> {
    let keys = text_in(graph, "buttonKeys").split([',', ';', '\n']);
    once_each(keys.map(button_key).filter(|key| !key.is_empty()))
}

/// The number a total has to pass, within its limits; `None` for a trigger without one.
pub fn threshold_of(graph: &Graph) -> Option<f64> {
    let (set, offered) = set_in_trigger(graph, "threshold")?;
    let chosen = set.as_f64().or_else(|| offered.default_value.as_f64())?;
    let whole = (chosen + 0.5).floor();
    let least = whole.max(offered.min.unwrap_or(1.0));
    Some(offered.max.map_or(least, |most| least.min(most)))
}

/// After how many days a member is told of; `None` when it isn't set within its limits.
pub fn member_days_of(graph: &Graph) -> Option<i64> {
    let mut nodes = graph.nodes.iter();
    let trigger = nodes.find(|node| DaysSince::of_trigger(&node.kind).is_some())?;
    let days = number(Some(trigger.setting("days"))).filter(|days| days.fract() == 0.0)?;
    Some(days as i64).filter(|days| (1..=MOST_MEMBER_DAYS).contains(days))
}

/// An emoji as it is compared: Discord gives only the name of a custom one, where
/// `<:kekw:123>` is pasted or `:kekw:` typed. U+FE0F goes away: a keyboard adds it, Discord
/// doesn't.
pub fn emoji_name(written: &str) -> String {
    let written = written.trim();
    let named = NAMED_EMOJI.captures(written);
    let name = named.and_then(|named| named.name("custom").or_else(|| named.name("typed")));
    name.map_or(written, |name| name.as_str())
        .replace('\u{fe0f}', "")
}

/// The key of a button, on the message as in the filter: what is typed `S'inscrire` on one
/// side is `s-inscrire` on both.
pub fn button_key(written: &str) -> String {
    let mut key = String::new();
    for letter in written.nfd().flat_map(char::to_lowercase) {
        if ('\u{300}'..='\u{36f}').contains(&letter) {
            continue;
        }
        if letter.is_ascii_alphanumeric() {
            key.push(letter);
        } else if !key.ends_with('-') {
            key.push('-');
        }
    }
    key.truncate(LONGEST_BUTTON_KEY);
    key.trim_matches('-').to_string()
}

fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| letter.is_whitespace() || matches!(letter, ',' | ';'))
        .filter(|word| !word.is_empty())
}

fn once_each(found: impl Iterator<Item = String>) -> Vec<String> {
    let mut kept = Vec::new();
    for one in found {
        if !kept.contains(&one) {
            kept.push(one);
        }
    }
    kept
}
