//! `POST /dashboard/{guild_id}/management/settings`: the channels, the roles and the
//! switches of the whole server. `guild::settings::save_settings` checks them on Discord and
//! writes them, with the sections that follow them.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use entities_servers::guild;
use form_shared::{
    camel_case, leave_labels_to_page, sent_in_camel_case,
    settings_parts::{ON, field_text, toggle},
};

const SWITCHES: [&str; 2] = ["github_releases_enabled", "cross_server_sanctions_enabled"];

#[form(
    schema = guild,
    fields = [
        log_channel_id, regulation_channel_id, meeting_announcement_channel_id,
        meeting_voice_channel_id, digest_channel_id, public_channel_id, config_channel_id,
        news_channel_id, moderator_role_id, base_staff_role_id, test_staff_role_id,
        github_releases_enabled, cross_server_sanctions_enabled
    ]
)]
pub struct GeneralSettings;

impl GeneralSettings {
    pub const NAME: &'static str = "shared_settings";

    /// What `guild::settings::save_settings` takes: a list left empty takes the channel or the
    /// role away.
    pub fn changes(&self) -> Value {
        let columns = Self::fields().unwrap_or_default().iter();
        let changes: Map<String, Value> = columns
            .map(|column| {
                let sent = field_text(&self.form, column);
                let value = if SWITCHES.contains(column) {
                    json!(sent == ON)
                } else {
                    json!(Some(sent).filter(|id| !id.is_empty()))
                };
                (camel_case(column), value)
            })
            .collect();
        Value::Object(changes)
    }
}

impl RuniqueForm for GeneralSettings {
    // Drawn by the page, as its lists and its switches.
    fn customize(form: &mut Forms) {
        for name in SWITCHES {
            toggle(form, name);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
