//! `POST /dashboard/{guild_id}/message-search/settings`: how long the messages are
//! kept, and the channels left out
//! (`pages::dashboard::moderation::message_search`).
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{entities::guild, formulaires::shared::once_each};

const DAYS: &str = "message_logging_retention_days";
/// How long the messages may be kept, in days.
const LONGEST_KEPT: i64 = 3_650;

// Turning the recording on or off is the business of its own button.
#[form(schema = guild, fields = [message_logging_retention_days])]
pub struct RecordingSettings;

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl RecordingSettings {
    /// The server is the one of the address, `{guild_id}`: `save` finds it there.
    pub const NAME: &'static str = "guild";
    /// The channels left out, picked in a list: no field picks several values
    /// for an array column. `clean` writes them in theirs.
    pub const IGNORED: &'static str = "ignored_channels";

    /// Gives the list its choices, `channels` as `(id, name)`.
    pub fn offer(&mut self, channels: Vec<(String, String)>) {
        let label = text("ms_ignored_channels_label");
        self.forms_mut()
            .field_choices(Self::IGNORED, &label, channels);
    }
}

#[async_trait]
impl RuniqueForm for RecordingSettings {
    fn customize(form: &mut Forms) {
        form.field(
            &NumericField::integer(DAYS)
                .min_i64(0, "")
                .max_i64(LONGEST_KEPT, ""),
        );
        // Asked by the browser, without the star of `field_required`. Sent empty
        // anyway, the column keeps its value.
        form.field_label(DAYS, &text("ms_retention_days"))
            .field_required(DAYS, false)
            .field_attr(DAYS, "required", "");
        form.field(&ChoiceField::new(Self::IGNORED).multiple());
        form.field_label(Self::IGNORED, &text("ms_ignored_channels_label"))
            .field_attr(Self::IGNORED, "aria-describedby", "ignored-help");
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let channels = once_each(self.cleaned_enums::<String>(Self::IGNORED));
        // A column that is no field: `save` writes it from here.
        self.add_value(
            "message_logging_ignored_channels",
            &json!(channels).to_string(),
        );
        Ok(())
    }
}
