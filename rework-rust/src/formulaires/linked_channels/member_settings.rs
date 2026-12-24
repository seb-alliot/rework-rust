//! `POST /dashboard/{guild_id}/channel-links/{link_id}/members/{member_id}/{setting}`:
//! which way a linked channel works, or how its messages are written; each is sent
//! alone, as soon as it changes. The bot writes it (`channelLinks.ts`).
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    entities::channel_link_group_member,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case, settings_parts::written},
};

#[form(schema = channel_link_group_member, fields = [mode, relay_mode])]
pub struct MemberSettings;

impl MemberSettings {
    pub const NAME: &'static str = "member";

    /// `setting` alone, as the bot's route reads it; `None` for another one.
    pub fn changed(&self, setting: &str) -> Option<Value> {
        let column = match setting {
            "mode" => "mode",
            "relayMode" => "relay_mode",
            _ => return None,
        };
        Some(json!({ setting: written(&self.form, column) }))
    }
}

impl RuniqueForm for MemberSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for (name, label) in [
            ("mode", "dashboard.channel_links_field_member_mode"),
            ("relay_mode", "dashboard.channel_links_field_relay_mode"),
        ] {
            // Left empty, it stays as it is.
            form.field_required(name, false)
                .field_attr(name, "aria-label", &t(label));
        }
    }
}
