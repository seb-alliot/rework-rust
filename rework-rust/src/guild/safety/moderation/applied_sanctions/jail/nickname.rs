//! The padlock before the name of a member in quarantine.
// Bot: jailNickname.ts.
use base_writing::sent_values::cut_text;

const PADLOCK: &str = "🔒 ";
/// Counted as the bot does, stricter than Discord: the name always passes.
const LONGEST: usize = 32;

pub(super) fn is_locked(nickname: Option<&str>) -> bool {
    nickname.is_some_and(|name| name.starts_with(PADLOCK))
}

pub(super) fn locked(shown_name: &str) -> String {
    let length = |text: &str| text.encode_utf16().count();
    if shown_name.starts_with(PADLOCK) && length(shown_name) <= LONGEST {
        return shown_name.to_string();
    }
    let kept = cut_text(shown_name, LONGEST - length(PADLOCK));
    format!("{PADLOCK}{}", kept.trim_end())
}
