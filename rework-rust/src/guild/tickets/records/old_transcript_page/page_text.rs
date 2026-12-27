//! The text of a piece of an old page.
use std::borrow::Cow;

use runique::prelude::Regex;

use super::patterns::{
    CHANNEL_MENTION, CODE_BLOCK, DELETED, EMOJI, EMPHASIS, INLINE_CODE, LINE_BREAK, LINK, STRONG,
    TAG, UNDERLINED, USER_MENTION,
};

/// The group `at` of the first match of `pattern` in `text`.
pub(super) fn first<'a>(pattern: &Regex, text: &'a str, at: usize) -> Option<&'a str> {
    Some(pattern.captures(text)?.get(at)?.as_str())
}

/// The characters written as entities. `&amp;` goes first: the order changes the result.
pub(super) fn unescaped(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
}

/// The text of a piece of page, in Discord's Markdown.
pub(super) fn without_tags(html: &str) -> String {
    let steps: [(&Regex, &str); 12] = [
        (&USER_MENTION, "${1}"),
        (&CHANNEL_MENTION, "${1}"),
        (&INLINE_CODE, "`${1}`"),
        (&CODE_BLOCK, "```\n${1}```"),
        (&STRONG, "**${1}**"),
        (&EMPHASIS, "*${1}*"),
        (&UNDERLINED, "__${1}__"),
        (&DELETED, "~~${1}~~"),
        (&LINK, "${1}"),
        (&EMOJI, "${1}"),
        (&LINE_BREAK, "\n"),
        (&TAG, ""),
    ];
    let mut text = Cow::Borrowed(html);
    for (pattern, written) in steps {
        // Only a text the pattern is in is written again.
        if let Cow::Owned(changed) = pattern.replace_all(&text, written) {
            text = Cow::Owned(changed);
        }
    }
    text.trim().to_string()
}
