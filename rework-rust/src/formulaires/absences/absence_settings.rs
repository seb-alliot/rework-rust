//! `POST /api/dashboard/guilds/{guild_id}/absences/config`: where the absences
//! are told, and which levels of the staff manage them
//! (`guild::absences::write_settings`).
use std::collections::HashSet;

use runique::prelude::{
    serde_json::{self, Value, json},
    *,
};

use crate::{
    entities::dashboard_feature_config,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const LEVELS: &str = "managerRoleLevels";

/// By hand: `webhookUrl`, kept in the `metadata` of the line, and
/// `managerRoleLevels`, a rule for each level.
#[form(
    schema = dashboard_feature_config,
    fields = [channel_id, notification_role_id, notify_via_discord_channel]
)]
pub struct AbsenceSettings;

impl AbsenceSettings {
    pub const NAME: &'static str = "absence_settings";
}

#[async_trait]
impl RuniqueForm for AbsenceSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field(&TextField::text("webhookUrl"));
        form.field(&JSONField::new(LEVELS));
    }

    /// The levels of the staff are a list of whole numbers, each kept once.
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != LEVELS {
            return true;
        }
        let sent = self.cleaned::<Value>(name).unwrap_or_default();
        let Ok(levels) = serde_json::from_value::<Option<Vec<i32>>>(sent) else {
            return refuse(self.forms_mut(), name, "api.absence_settings_invalid");
        };
        let mut levels = levels.unwrap_or_default();
        let mut seen = HashSet::new();
        levels.retain(|level| seen.insert(*level));
        self.add_value(name, &json!(levels).to_string());
        true
    }
}
