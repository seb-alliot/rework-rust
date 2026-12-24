//! The games of a server: `/dashboard/{guild_id}/fun`.
mod emoji_riddle;
mod fun_settings;
mod page_parts;

pub use emoji_riddle::EmojiRiddle;
pub use fun_settings::FunSettings;
pub use page_parts::{GameChannels, WrittenRiddle};
