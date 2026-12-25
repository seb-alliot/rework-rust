//! `PUT /api/dashboard/guilds/{guild_id}/patch-notes`: where the server
//! receives what is new (`guild::update_channel`, which gives
//! `broadcast_followed_source_id` and asks Discord whether the bot can use the
//! channel).
use runique::{prelude::*, translation::t};

use base::common::writing::format::is_discord_id;
use entities_servers::guild;
use form_shared::{leave_labels_to_page, name_field_as, refuse};

const CHANNEL: &str = "broadcast_channel_id";
const INVALID: &str = "api.channel_invalid";

#[form(schema = guild, fields = [broadcast_channel_id])]
pub struct NewsChannel;

impl NewsChannel {
    /// `save` changes the server of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";

    pub fn channel_id(&self) -> String {
        self.cleaned(CHANNEL).unwrap_or_default()
    }
}

#[async_trait]
impl RuniqueForm for NewsChannel {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        name_field_as(form, CHANNEL, "channelId");
        // A server may have none, but none can be picked.
        if let Some(channel) = form.field_mut(CHANNEL) {
            channel.set_required(true, Some(t(INVALID).as_ref()));
        }
        let pick = t("dashboard.upd_channel_placeholder");
        form.field_placeholder(CHANNEL, &pick)
            .field_attr(CHANNEL, "aria-label", &pick);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let is_known = name != CHANNEL
            || self
                .cleaned::<String>(name)
                .is_some_and(|channel| is_discord_id(&channel));
        is_known || refuse(&mut self.form, name, INVALID)
    }
}
