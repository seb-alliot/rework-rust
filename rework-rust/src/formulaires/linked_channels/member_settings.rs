//! `PATCH …/channel-links/{group_id}/members/{member_id}`: which way a linked
//! channel works, and how its messages are written. The bot's route
//! (`channelLinks.ts`), which also turns the channel on and off.
use runique::{prelude::*, translation::t};

use crate::{
    entities::channel_link_group_member,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = channel_link_group_member, fields = [mode, relay_mode])]
pub struct MemberSettings;

impl MemberSettings {
    /// `save` changes the channel of the address, `{member_id}`.
    pub const NAME: &'static str = "member";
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
