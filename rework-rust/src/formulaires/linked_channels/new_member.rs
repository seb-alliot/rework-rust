//! `POST /dashboard/{guild_id}/channel-links/{link_id}/members`: one more channel in a
//! link. The bot writes it, and the webhook of the channel.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    entities::channel_link_group_member,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case, settings_parts::written},
};

#[form(schema = channel_link_group_member, fields = [guild_id, channel_id, mode])]
pub struct NewMember;

impl NewMember {
    pub const NAME: &'static str = "new_member";

    /// What the bot's route reads.
    pub fn body(&self) -> Value {
        json!({
            "guildId": written(&self.form, "guild_id"),
            "channelId": written(&self.form, "channel_id"),
            "mode": written(&self.form, "mode"),
        })
    }
}

impl RuniqueForm for NewMember {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        let missing = t("dashboard.channel_links_err_add_member");
        for name in ["guild_id", "channel_id"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&missing));
            }
        }
    }
}
