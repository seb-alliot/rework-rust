//! What a member sends from the tools of the studio, for the bot to do on Discord.
mod channel_names;
mod drawn_images;
mod emoji_deletion;
mod role_color;

pub use channel_names::ChannelNames;
pub use drawn_images::{DrawnEmojis, DrawnSticker, RoleIcon};
pub use emoji_deletion::EmojiDeletion;
pub use role_color::RoleColor;
