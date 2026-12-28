//! The titles of the bot's embeds: the emoji their words call for, and a link
//! Discord does draw.
use super::emoji_letters::{is_emoji, is_joined_to_emoji, is_picture};
use crate::server_content::emojis::custom_emoji;

/// The bot's emoji for a title with one of these words: the first line that
/// matches wins.
const BY_WORD: [(&str, &[&str]); 12] = [
    (
        ":ktb_check:",
        &[
            "succès",
            "réussi",
            "validé",
            "confirmé",
            "terminé",
            "success",
        ],
    ),
    (
        ":ktb_cross:",
        &[
            "erreur",
            "échec",
            "impossible",
            "annulé",
            "non trouvé",
            "error",
        ],
    ),
    (
        ":ktb_warn:",
        &["attention", "avertissement", "warn", "expire"],
    ),
    (":ktb_stats:", &["statistique", "stats", "analytics"]),
    (
        ":ktb_trophy:",
        &["classement", "leaderboard", "top 10", "trophée"],
    ),
    (":ktb_settings:", &["config", "paramètre", "setup"]),
    (
        ":ktb_shield:",
        &[
            "casier",
            "sanction",
            "infraction",
            "modération",
            "bannissement",
            "exclusion",
            "ban",
            "kick",
            "mute",
            "timeout",
        ],
    ),
    (":ktb_ticket:", &["ticket", "support"]),
    (
        ":ktb_coins:",
        &[
            "rpg", "pièce", "coins", "boutique", "shop", "argent", "banque",
        ],
    ),
    (":ktb_profile:", &["profil"]),
    (
        ":ktb_news:",
        &["actualité", "news", "youtube", "twitch", "rss"],
    ),
    (":ktb_info:", &["info", "aide", "help", "système"]),
];

const JOINED_AS_EMOJI: char = '\u{fe0f}';

pub(super) fn emoji_for(title: &str) -> Option<&'static str> {
    let title = title.to_lowercase();
    BY_WORD
        .iter()
        .find(|(_, words)| words.iter().any(|word| title.contains(word)))
        .map(|(emoji, _)| *emoji)
}

/// Whether the title brings its own emoji. As in the bot, some plain signs
/// count too: arrows, dashes.
pub(super) fn starts_with_emoji(title: &str) -> bool {
    let is_sign = |letter: char| {
        matches!(u32::from(letter),
            0x2011..=0x27bf | 0xe000..=0xf8ff | 0x1_f000..=0x1_f3ff
            | 0x1_f400..=0x1_f7ff | 0x1_f910..=0x1_f9ff)
    };
    custom_emoji(title).is_some() || title.starts_with(is_sign)
}

/// `label` leading to `url`, `None` when it can't: Discord shows the raw writing
/// of a link with an emoji inside, so it covers the text alone.
pub(super) fn link(label: &str, url: &str) -> Option<String> {
    let url = url.trim();
    let is_web = ["https://", "http://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
            && url.len() > scheme.len()
    });
    if !is_web || url.contains(|letter: char| letter.is_whitespace() || "<>".contains(letter)) {
        return None;
    }

    let text_start = after_emojis(label);
    let (before, rest) = label.split_at(text_start);
    let text_end = rest
        .char_indices()
        .map(|(place, _)| place)
        .find(|place| emoji_length(rest[*place..].trim_start()).is_some())
        .unwrap_or(rest.len());
    let (text, after) = rest.split_at(text_end);
    if text.is_empty() {
        return None;
    }
    let text = text.replace('[', "\\[").replace(']', "\\]");
    let url = url.replace('(', "%28").replace(')', "%29");
    Some(format!("{before}[{text}]({url}){after}"))
}

/// Where the emojis and the spaces `label` starts with end.
fn after_emojis(label: &str) -> usize {
    let mut rest = label.trim_start();
    while let Some(length) = emoji_length(rest) {
        rest = rest[length..].trim_start();
    }
    label.len() - rest.len()
}

/// The length of the emoji `text` starts with.
fn emoji_length(text: &str) -> Option<usize> {
    if let Some((_, length)) = custom_emoji(text) {
        return Some(length);
    }
    let mut letters = text.chars();
    let first = letters.next()?;
    let is_drawn =
        is_emoji(first) || (is_picture(first) && letters.next() == Some(JOINED_AS_EMOJI));
    if !is_drawn {
        return None;
    }
    let after = text[first.len_utf8()..].trim_start_matches(is_joined_to_emoji);
    Some(text.len() - after.len())
}
