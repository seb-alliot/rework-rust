//! The language, the time, the channels and the roles of a server:
//! `/dashboard/{guild_id}/management` and the home page.
mod bot_language;
mod general_settings;
mod time_zone;

pub use bot_language::BotLanguage;
pub use general_settings::GeneralSettings;
pub use time_zone::TimeZone;
