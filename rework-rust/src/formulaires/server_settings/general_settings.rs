//! `PATCH /api/dashboard/guilds/{guild_id}/settings` and
//! `PUT /api/dashboard/guilds/{guild_id}/settings`: the channels, the roles and
//! the switches of a server (`guild::settings::write`). `messageTemplate` and
//! `sidebarFavorites` are kept with the dashboard; the switches of the networks
//! belong to their sections.
use runique::prelude::{serde_json::json, *};

use crate::{
    common::format::discord_id_in,
    entities::guild,
    formulaires::shared::{leave_labels_to_page, refuse, sent_as, sent_in_camel_case},
};

#[form(
    schema = guild,
    fields = [
        status_check_channel_id, log_channel_id, log_ignored_channel_ids, config_channel_id,
        public_channel_id, news_channel_id, digest_channel_id, meeting_announcement_channel_id,
        meeting_voice_channel_id, sanction_alert_channel_id, moderator_role_id,
        base_staff_role_id, test_staff_role_id, regulation_channel_id, regulation_role_id,
        regulation_verification_enabled, regulation_lock_enabled, propagate_sanctions,
        cross_server_sanctions_enabled, sanction_report_enabled, sanction_report_skip_bots,
        analytics_enabled, translation_enabled, code_police_enabled, github_releases_enabled,
        digest_enabled, auto_thread_enabled
    ]
)]
pub struct GeneralSettings;

impl GeneralSettings {
    /// `save` changes the server of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
}

#[async_trait]
impl RuniqueForm for GeneralSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        sent_as(form, "status_check_channel_id", "discordChannel");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let field = &self.form.fields()[name];
        if field.value().is_empty() || field.is_locked() {
            return true;
        }
        match name {
            "log_ignored_channel_ids" => {
                let Some(channels) = self.cleaned::<Vec<String>>(name) else {
                    return refuse(&mut self.form, name, "api.settings_invalid");
                };
                let mut known = HashSet::new();
                let ids: Vec<String> = channels
                    .iter()
                    .filter_map(|channel| discord_id_in(channel))
                    .filter(|id| known.insert(id.clone()))
                    .collect();
                self.add_value(name, &json!(ids).to_string());
            }
            // The column the bot reads.
            "propagate_sanctions" => {
                let is_on = self.cleaned::<bool>(name).unwrap_or_default();
                self.add_value("sanction_sync_enabled", &is_on.to_string());
            }
            // The identifier alone, or in a mention.
            _ if name.ends_with("_channel_id") || name.ends_with("_role_id") => {
                let chosen = self.cleaned::<String>(name).unwrap_or_default();
                self.add_value(name, &discord_id_in(&chosen).unwrap_or_default());
            }
            _ => {}
        }
        true
    }
}
