//! The moderation of nicknames: `/dashboard/{guild_id}/nickname-moderation`.
mod banned_word;
mod banned_word_switch;

pub use banned_word::BannedWord;
pub use banned_word_switch::BannedWordSwitch;
