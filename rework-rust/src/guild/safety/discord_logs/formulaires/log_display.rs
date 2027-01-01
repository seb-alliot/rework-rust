//! `POST /dashboard/{guild_id}/logs/settings/display`: the format, the files and the
//! memory. `guild::discord_logs::changes::publication` keeps the limits and the refusals.
use runique::prelude::serde_json::{Value, json};

use crate::publication_settings::PublicationSettings;
use form_shared::{
    page_form::{
        Sent::{Toggle, Words},
        page_form,
    },
    settings_parts::{CheckedFields, field_text},
};

page_form!(
    /// How the logs look.
    LogDisplay,
    "log_display",
    &[
        ("format", Words),
        ("attachmentCopy", Toggle),
        ("messageCacheHours", Words)
    ],
);

impl LogDisplay {
    /// Only what differs from what is `saved`: the journal names it.
    pub fn change(&self, saved: Option<&PublicationSettings>) -> Value {
        let mut body = json!({});
        let format = field_text(&self.form, "format");
        if !format.is_empty() && saved.is_none_or(|saved| saved.format != format) {
            body["format"] = json!(format);
        }
        let copies = self.is_on("attachmentCopy");
        if saved.is_none_or(|saved| saved.attachment_copy != copies) {
            body["attachmentCopy"] = json!(copies);
        }
        let hours = field_text(&self.form, "messageCacheHours").parse::<i32>();
        if let Ok(hours) = hours
            && saved.is_none_or(|saved| saved.message_cache_hours != hours)
        {
            body["messageCacheHours"] = json!(hours);
        }
        body
    }
}
