//! `PUT /api/dashboard/guilds/{guild_id}/appeals/config`: how the server takes
//! appeals (`guild::moderation::ban_appeals::change_settings::change`).
//! `appealableTypes`, `cooldownByType` and `formIdByType` go as JSON;
//! `createDefaultForm` isn't a column.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::{
    common::sent_values::{number, text},
    entities::ban_appeal_config,
    formulaires::shared::{leave_labels_to_page, sent_as, sent_in_camel_case},
};

/// The sanctions a member may contest, in the order the page lists them.
const CONTESTABLE: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];
/// In days.
const LONGEST_WINDOW: i32 = 3_650;

#[form(
    schema = ban_appeal_config,
    fields = [
        appeal_verification_level, form_id, staff_channel_id, invite_channel_id, cooldown_days,
        welcome_text, accept_message, deny_message, notify_on_ban_dm, appeal_verification,
        appeal_save_ip, appeal_save_device, appealable_types, max_sanctions_per_appeal,
        appeal_window_days, cooldown_by_type, form_id_by_type, notify_on_sanction_dm,
        exclude_issuing_moderator, notify_issuing_moderator
    ]
)]
pub struct AppealSettings;

impl AppealSettings {
    pub const NAME: &'static str = "settings";
}

fn days_of(sent: &Value) -> Option<Value> {
    let days = number(Some(sent)).filter(|days| *days >= 0.0)?;
    Some(json!(days.round().min(365.0) as i32))
}

fn form_of(sent: &Value) -> Option<Value> {
    let form_id = text(Some(sent));
    (!form_id.is_empty()).then(|| json!(form_id))
}

#[async_trait]
impl RuniqueForm for AppealSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        sent_as(form, "notify_on_ban_dm", "notifyOnBanDM");
        sent_as(form, "notify_on_sanction_dm", "notifyOnSanctionDM");
        // Left empty, these stay as they are.
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let kept = match name {
            "cooldown_days" => self
                .cleaned::<i32>(name)
                .map(|days| days.clamp(0, 365).to_string()),
            "max_sanctions_per_appeal" => self
                .cleaned::<i32>(name)
                .map(|most| most.clamp(1, 10).to_string()),
            // None for a sanction of any age.
            "appeal_window_days" => self
                .cleaned::<i32>(name)
                .filter(|days| *days > 0)
                .map(|days| days.min(LONGEST_WINDOW).to_string()),
            "appealable_types" => self.cleaned::<Vec<String>>(name).map(|sent| {
                let mut kinds = Vec::from(CONTESTABLE);
                kinds.retain(|kind| sent.iter().any(|sent| sent == kind));
                json!(kinds).to_string()
            }),
            // What is set for some of the sanctions only.
            "cooldown_by_type" | "form_id_by_type" => {
                let read = if name == "form_id_by_type" {
                    form_of
                } else {
                    days_of
                };
                let sent = self.cleaned::<Value>(name).unwrap_or_default();
                let set: Map<String, Value> = CONTESTABLE
                    .into_iter()
                    .filter_map(|kind| Some((kind.to_string(), read(sent.get(kind)?)?)))
                    .collect();
                (!set.is_empty()).then(|| Value::Object(set).to_string())
            }
            _ => return true,
        };
        self.add_value(name, &kept.unwrap_or_default());
        true
    }
}
