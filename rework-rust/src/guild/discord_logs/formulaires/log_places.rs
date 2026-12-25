//! `POST /dashboard/{guild_id}/logs/config`: the usual channel of the logs, and
//! the channels they leave out (`pages::dashboard::moderation::discord_logs`).
//! `guild::settings::save_settings` checks and saves them.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::writing::format::discord_id_in;
use entities_servers::guild;
use form_shared::once_each;

const CHANNEL: &str = "log_channel_id";

#[form(schema = guild, fields = [log_channel_id])]
pub struct LogPlaces;

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl LogPlaces {
    pub const NAME: &'static str = "log_places";
    /// The channels left out, picked in a list: no field picks several values for
    /// an array column.
    pub const IGNORED: &'static str = "ignored_channels";

    /// Gives the lists their choices, as `(id, name)`.
    pub fn offer(&mut self, channels: Vec<(String, String)>, ignorable: Vec<(String, String)>) {
        let form = self.forms_mut();
        form.field_choices(CHANNEL, "", channels);
        form.field_choices(Self::IGNORED, &text("lg_ignored_channels"), ignorable);
    }

    /// What `guild::settings::save_settings` takes.
    pub fn body(&self) -> Value {
        let channel = self.cleaned::<String>(CHANNEL);
        json!({
            "logChannelId": channel.as_deref().and_then(discord_id_in),
            "logIgnoredChannelIds": once_each(self.cleaned_enums::<String>(Self::IGNORED)),
        })
    }
}

#[async_trait]
impl RuniqueForm for LogPlaces {
    fn customize(form: &mut Forms) {
        let placeholder = text("lg_select_channel_ph");
        form.field(&ChoiceField::new(CHANNEL));
        form.field_placeholder(CHANNEL, &placeholder)
            .field_attr(CHANNEL, "data-searchable-select", "")
            .field_attr(CHANNEL, "data-clearable", "")
            .field_attr(CHANNEL, "data-placeholder", &placeholder)
            .field_attr(CHANNEL, "data-show-id", "false")
            .field_attr(CHANNEL, "aria-describedby", "log-channel-help");
        form.field(&ChoiceField::new(Self::IGNORED).multiple());
        form.field_label(Self::IGNORED, &text("lg_ignored_channels"))
            .field_attr(Self::IGNORED, "aria-describedby", "log-ignored-help");
    }
}
