//! `POST /dashboard/{guild_id}/channel-names/rename`: the new name of each channel
//! picked, or its former one. The bot checks them, and says why it refuses.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{ids_sent, several_ids};

/// The channels to rename; `name_{id}` holds the name of each.
const CHANNEL: &str = "channel";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ChannelNames {
    pub form: Forms,
}

impl ChannelNames {
    pub const NAME: &'static str = "channel_names";

    pub fn count(&self) -> usize {
        ids_sent(&self.form, CHANNEL).len()
    }

    /// What the bot reads. `sent`: everything the form holds, for the names.
    pub fn body(&self, sent: &StrMap) -> Value {
        let ids = ids_sent(&self.form, CHANNEL);
        let channels: Vec<Value> = ids
            .iter()
            .map(|id| {
                let name = sent.get(&format!("name_{id}"));
                json!({ "id": id, "name": name.map_or("", String::as_str) })
            })
            .collect();
        json!({ "channels": channels })
    }
}

impl FormAccess for ChannelNames {
    impl_form_access!();

    // Written by the script of the page.
    fn register_fields(form: &mut Forms) {
        several_ids(form, CHANNEL);
    }
}

impl RuniqueForm for ChannelNames {}
