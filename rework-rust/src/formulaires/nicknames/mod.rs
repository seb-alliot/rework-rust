//! The moderation of nicknames: `/dashboard/{guild_id}/security/filters/nicknames`.
mod banned_word;
mod banned_word_switch;
mod exceptions;

pub use banned_word::BannedWord;
pub use banned_word_switch::BannedWordSwitch;
pub use exceptions::{AllowedNickname, ExemptMember};
