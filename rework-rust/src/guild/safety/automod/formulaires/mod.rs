//! What is watched on a server, Aegis, emojis and server tags:
//! `/dashboard/{guild_id}/security/aegis` and `/dashboard/{guild_id}/security/filters`.
pub(crate) mod aegis_settings;
pub mod emoji_ban;
mod tag_automod_settings;
mod tag_rule;
pub mod tag_sanctions;
mod tested_sentence;

pub use aegis_settings::AegisSettings;
pub use emoji_ban::{EmojiBan, NewEmojiBan, Picked};
pub use tag_automod_settings::TagAutomodSettings;
pub use tag_rule::TagRule;
pub use tested_sentence::TestedSentence;
