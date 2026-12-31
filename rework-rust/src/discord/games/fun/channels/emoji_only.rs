//! Only emojis are written there.
use runique::prelude::{LazyLock, Regex};

use super::played::{BRIEFLY, Played};
use discord_shared::language::said_with;

const OF_SERVER: &str = r"<a?:[0-9A-Za-z_]{2,32}:[0-9]{17,20}>";

/// Besides the pictures: the emojis of a server, the skin tones, the flags (by letters, or
/// by tags for Scotland and Wales) and the numbered keys.
static EMOJIS_ALONE: LazyLock<Regex> = LazyLock::new(|| {
    let emojis = [
        OF_SERVER,
        r"\p{Extended_Pictographic}",
        r"\p{Emoji_Modifier}",
        r"\p{Regional_Indicator}",
        r"[0-9#*]\x{FE0F}?\x{20E3}",
        r"[\x{E0020}-\x{E007F}\x{200D}\x{FE0F}\s]",
    ];
    let pattern = format!("^(?:{})+$", emojis.join("|"));
    Regex::new(&pattern).expect("the pattern is valid")
});

/// What isn't only marks and spaces.
static HAS_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    let pattern =
        format!(r"{OF_SERVER}|\p{{Extended_Pictographic}}|\p{{Regional_Indicator}}|\x{{20E3}}");
    Regex::new(&pattern).expect("the pattern is valid")
});

pub async fn play(played: &Played<'_>) {
    let content = played.message.content.as_str();
    // A file alone is left there.
    if played.text().is_empty() || EMOJIS_ALONE.is_match(content) && HAS_EMOJI.is_match(content) {
        return;
    }
    played.remove().await;
    let values = [("user", played.user.as_str())];
    let text = said_with(played.lang().await, "y1_fun_emoji_only", &values);
    played.say_for(BRIEFLY, text).await;
}
