//! `PATCH /api/dashboard/guilds/{guild_id}/message-logs/config`: what is kept
//! of the messages (`guild::message_logs::recording::write`). `ignoredChannels`
//! goes as a JSON list.
use runique::prelude::*;

use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

const DAYS: &str = "message_logging_retention_days";
/// How long the messages may be kept, in days.
const LONGEST_KEPT: i32 = 3_650;

#[form(
    schema = guild,
    fields = [
        message_logging_enabled, message_logging_retention_days,
        message_logging_ignored_channels
    ]
)]
pub struct RecordingSettings;

impl RecordingSettings {
    /// The server is the one of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
}

#[async_trait]
impl RuniqueForm for RecordingSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, "message_logging_enabled", "enabled");
        sent_as(form, DAYS, "retentionDays");
        sent_as(form, "message_logging_ignored_channels", "ignoredChannels");
        // Left empty, it stays as it is.
        form.field_required(DAYS, false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == DAYS
            && let Some(days) = self.cleaned::<i32>(name)
        {
            self.add_value(name, &days.clamp(0, LONGEST_KEPT).to_string());
        }
        true
    }
}
