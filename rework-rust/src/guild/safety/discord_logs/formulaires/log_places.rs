//! Where the logs go, `/dashboard/{guild_id}/logs/settings`: the usual channel, those left
//! out, and one for each family.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::FAMILIES;
use entities_servers::guild;
use form_shared::{
    leave_labels_to_page, name_field_as,
    page_form::{Sent::Several, page_form},
    settings_parts::{field_text, ids_sent},
};

const CHANNEL: &str = "log_channel_id";

/// `POST …/channel`: `guild::settings::save_settings` checks and saves it.
#[form(schema = guild, fields = [log_channel_id])]
pub struct LogPlaces;

impl LogPlaces {
    pub const NAME: &'static str = "log_places";

    pub fn change(&self) -> Value {
        json!({ "logChannelId": field_text(&self.form, CHANNEL) })
    }
}

impl RuniqueForm for LogPlaces {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        form.field_required(CHANNEL, false);
        name_field_as(form, CHANNEL, "channel");
    }
}

page_form!(
    /// `POST …/ignored`: saved by the same route.
    IgnoredChannels,
    "log_ignored_channels",
    &[("channels", Several)],
);

impl IgnoredChannels {
    pub fn change(&self) -> Value {
        json!({ "logIgnoredChannelIds": ids_sent(&self.form, "channels") })
    }
}

/// `POST …/families`: a family without a channel of its own follows the usual one.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct FamilyChannels {
    pub form: Forms,
}

fn channel_of(family: &str) -> String {
    format!("channel_{family}")
}

impl FamilyChannels {
    pub const NAME: &'static str = "log_families";

    pub fn change(&self) -> Value {
        let channels: Map<String, Value> = FAMILIES
            .into_iter()
            .map(|family| (family, field_text(&self.form, &channel_of(family))))
            .filter(|(_, channel)| !channel.is_empty())
            .map(|(family, channel)| (family.to_string(), channel.into()))
            .collect();
        json!({ "categoryChannels": channels })
    }
}

impl FormAccess for FamilyChannels {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for family in FAMILIES {
            form.field(&TextField::plaintext(&channel_of(family)));
        }
    }
}

impl RuniqueForm for FamilyChannels {}
