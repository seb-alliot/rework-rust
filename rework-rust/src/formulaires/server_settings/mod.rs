//! The language, the time, the channels and the roles of a server:
//! `/dashboard/{guild_id}/management`, `/alerts`, the home page and `/setup`.
mod alert_settings;
mod bot_language;
mod general_settings;
mod server_layout;
mod time_zone;

pub use alert_settings::AlertSettings;
pub use bot_language::BotLanguage;
pub use general_settings::GeneralSettings;
pub use server_layout::ServerLayout;
pub use time_zone::TimeZone;
