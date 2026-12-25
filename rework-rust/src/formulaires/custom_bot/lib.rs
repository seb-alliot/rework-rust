//! The bot a server brings: `/dashboard/{guild_id}/custom-bot`.
mod bot_profile;
mod bot_token;

pub use bot_profile::{ACTIVITIES, BIO_MAX, BotProfile, STATUSES};
pub use bot_token::BotToken;
