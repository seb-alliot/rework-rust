//! `POST /dashboard/{guild_id}/logs/settings/types`: which kinds of events the bot
//! writes, and where. `guild::discord_logs::changes::events` checks each channel.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::EVENT_TYPES;
use form_shared::settings_parts::{CheckedFields, id_sent, ids_sent, toggle};

/// The kinds the page shows, each in its own hidden field: the others stay as they are.
const SHOWN: &str = "types";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct EventRouting {
    pub form: Forms,
}

/// The two fields of the events `kind`.
fn switch_of(kind: &str) -> String {
    format!("on_{kind}")
}

fn channel_of(kind: &str) -> String {
    format!("channel_{kind}")
}

impl EventRouting {
    pub const NAME: &'static str = "event_routing";

    /// What is saved of the kinds shown.
    pub fn change(&self) -> Value {
        let shown = ids_sent(&self.form, SHOWN);
        let settings: Vec<Value> = EVENT_TYPES
            .iter()
            .filter(|kind| shown.iter().any(|shown| shown == *kind))
            .map(|kind| {
                json!({
                    "eventType": kind,
                    "enabled": self.is_on(&switch_of(kind)),
                    "channelId": id_sent(&self.form, &channel_of(kind)),
                })
            })
            .collect();
        json!({ "configs": settings })
    }
}

impl FormAccess for EventRouting {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(SHOWN));
        for kind in EVENT_TYPES {
            toggle(form, &switch_of(kind));
            form.field(&TextField::plaintext(&channel_of(kind)));
        }
    }
}

impl RuniqueForm for EventRouting {}
