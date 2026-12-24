//! The birthdays: `/dashboard/{guild_id}/birthdays`.
mod birthday_panel;
mod birthday_settings;

pub use birthday_panel::BirthdayPanel;
pub use birthday_settings::{BirthdaySettings, extra_message_field, free_field};
