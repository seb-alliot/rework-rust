//! How the logs look on Discord, and how long the messages are remembered.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{address_of, preview, saved::Saved};
use guild_discord_logs::publication_settings::{FORMATS, MEMORY_HOURS};
use tools::{
    discord::discord_conversation::ShownMessage,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct Display {
    address: String,
    /// `None` when they can't be read.
    settings: Option<Settings>,
}

#[derive(Serialize)]
struct Settings {
    format: String,
    formats: Vec<Segment>,
    /// A log in this format.
    preview: Vec<ShownMessage>,
    copies_files: bool,
    hours: String,
    hours_choices: Vec<Segment>,
}

/// As `components/actions/segmented.html` takes it.
#[derive(Serialize)]
struct Segment {
    value: String,
    label: String,
}

impl Display {
    pub fn of(saved: &Saved, guild_id: &str, zone: &Tz) -> Self {
        let settings = saved.settings.as_ref().map(|settings| Settings {
            format: settings.format.clone(),
            formats: FORMATS
                .iter()
                .map(|format| Segment {
                    value: (*format).to_string(),
                    label: text(&format!("lg_format_{format}")),
                })
                .collect(),
            preview: preview::drawn(&settings.format, zone),
            copies_files: settings.attachment_copy,
            hours: settings.message_cache_hours.to_string(),
            hours_choices: MEMORY_HOURS
                .iter()
                .map(|hours| {
                    let hours = hours.to_string();
                    Segment {
                        label: text_with("lg_message_cache_hours", &[("hours", &hours)]),
                        value: hours,
                    }
                })
                .collect(),
        });
        Self {
            address: address_of(guild_id, "display"),
            settings,
        }
    }
}
