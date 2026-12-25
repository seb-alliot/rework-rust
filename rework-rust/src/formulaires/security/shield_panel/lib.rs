//! `POST …/raid-protection/shield/panel`: where the panel of the alert level is
//! posted. The bot's route (`raidProtection.ts`), which also refuses a channel
//! everyone sees, makes one when `create` is sent, and writes the message it
//! posted (`shield_panel_message_id`).
use runique::{prelude::*, translation::t};

use base::common::writing::format::is_discord_id;
use entities_protection::raid_protection_config;
use form_shared::{leave_labels_to_page, name_field_as, refuse};

const CHANNEL: &str = "shield_panel_channel_id";
const NO_CHANNEL: &str = "bot.x8_shield_post_no_channel";

#[form(schema = raid_protection_config, fields = [shield_panel_channel_id])]
pub struct ShieldPanel;

impl ShieldPanel {
    pub const NAME: &'static str = "protection";
}

#[async_trait]
impl RuniqueForm for ShieldPanel {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        name_field_as(form, CHANNEL, "channelId");
        // A server may have no panel, but none can be picked.
        if let Some(channel) = form.field_mut(CHANNEL) {
            channel.set_required(true, Some(t(NO_CHANNEL).as_ref()));
        }
        form.field_placeholder(CHANNEL, &t("dashboard.shd_pick_channel"))
            .field_attr(CHANNEL, "aria-label", &t("dashboard.shd_panel"));
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let is_known = name != CHANNEL
            || self
                .cleaned::<String>(name)
                .is_some_and(|channel| is_discord_id(&channel));
        is_known || refuse(&mut self.form, name, NO_CHANNEL)
    }
}
