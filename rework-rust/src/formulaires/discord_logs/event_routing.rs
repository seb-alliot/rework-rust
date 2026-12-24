//! `POST /dashboard/{guild_id}/logs/config/events`: which kinds of events the bot
//! writes, and where. It saves them: it checks each channel on Discord.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::guild::discord_logs::EVENT_TYPES;

/// The longest identifier of Discord.
const LONGEST_ID: u32 = 20;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct EventRouting {
    pub form: Forms,
}

/// The two fields of the events `kind`: the page names them the same.
fn switch_of(kind: &str) -> String {
    format!("enabled_{kind}")
}

fn channel_of(kind: &str) -> String {
    format!("channel_{kind}")
}

impl EventRouting {
    pub const NAME: &'static str = "event_routing";

    /// What the bot is sent: every kind of event.
    pub fn body(&self) -> Value {
        let settings: Vec<Value> = EVENT_TYPES
            .iter()
            .map(|kind| {
                let channel = self.cleaned::<String>(&channel_of(kind));
                json!({
                    "eventType": kind,
                    "enabled": self.cleaned::<bool>(&switch_of(kind)).unwrap_or_default(),
                    "channelId": channel.filter(|id| !id.is_empty()),
                })
            })
            .collect();
        json!({ "configs": settings })
    }
}

impl FormAccess for EventRouting {
    impl_form_access!();

    // Drawn by the page, which writes the channels once for all the lists.
    fn register_fields(form: &mut Forms) {
        for kind in EVENT_TYPES {
            form.field(&BooleanField::new(&switch_of(kind)).checked_value("on"));
            form.field(&TextField::plaintext(&channel_of(kind)).max_length(LONGEST_ID, ""));
        }
    }
}

impl RuniqueForm for EventRouting {}
