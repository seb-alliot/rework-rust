//! Putting what another bot or the staff wrote in the form Kotbo keeps.
use runique::prelude::serde_json::Value;

use super::Reading;
use crate::patterns::{EMOJI, MEMBER_COUNT, MEMBER_MENTION, SERVER_EMOJI};
use base_writing::sent_values::cut_text;

/// A field of an embed, empty when it isn't there.
pub fn text_of<'a>(embed: &'a Value, name: &str) -> &'a str {
    embed[name].as_str().unwrap_or_default()
}

/// On one line and without its marks, `longest` at the most.
pub fn clean(text: &str, longest: usize) -> String {
    let text = text.replace("**", "").replace("__", "").replace('`', "");
    let words: Vec<&str> = text.split_whitespace().collect();
    cut_text(&words.join(" "), longest).to_string()
}

pub fn first_emoji(text: &str) -> Option<&str> {
    EMOJI.find(text).map(|found| found.as_str())
}

impl Reading<'_> {
    /// The emoji when Kotbo can show it: that of another server would be written as a raw
    /// code.
    pub fn usable<'a>(&self, emoji: &'a str) -> Option<&'a str> {
        match SERVER_EMOJI.captures(emoji) {
            Some(found) => self.emojis.contains(&found[1]).then_some(emoji),
            None => Some(emoji),
        }
    }

    /// The message read greets one member and counts those of its day: both become the
    /// variables of Kotbo again.
    pub fn as_template(&self, text: &str) -> String {
        let text = MEMBER_MENTION.replace_all(text, "{user}");
        let name = self.server.name.as_str();
        let text = if name.is_empty() {
            text.into_owned()
        } else {
            text.replace(name, "{server}")
        };
        let text = MEMBER_COUNT.replace_all(&text, "{memberCount} $1");
        text.trim().to_string()
    }
}
