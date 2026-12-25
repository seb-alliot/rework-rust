//! `POST /dashboard/{guild_id}/management/section`: where the bot writes for one
//! section of the dashboard, and the role it warns.
use runique::prelude::{serde_json::json, *};
use sea_orm::ActiveValue::Unchanged;

use base::common::writing::format::discord_id_in;
use entities_settings::dashboard_feature_config as section;

/// The only section whose alerts the bot sends as these settings say.
pub const ALERTING: &str = "absences";

/// Where the address of the webhook is kept, among what else the section keeps.
const WEBHOOK: &str = "webhookUrl";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SectionLine {
    pub form: Forms,
}

impl SectionLine {
    pub const NAME: &'static str = "section_line";

    /// Writes the line of the section `key`; `false` when the server has none.
    pub async fn write<C: ConnectionTrait>(
        &self,
        db: &C,
        guild_id: &str,
        key: &str,
    ) -> Result<bool, DbErr> {
        let line = section::Entity::find()
            .filter(section::Column::GuildId.eq(guild_id))
            .filter(section::Column::FeatureKey.eq(key))
            .one(db)
            .await?;
        let Some(line) = line else {
            return Ok(false);
        };
        let chosen = |name: &str| discord_id_in(&self.cleaned::<String>(name)?);
        let is_on = |name: &str| self.cleaned::<bool>(name).unwrap_or_default();
        let mut row = section::ActiveModel {
            id: Unchanged(line.id),
            channel_id: Set(chosen("channel_id")),
            notification_role_id: Set(chosen("notification_role_id")),
            ..<section::ActiveModel as Default>::default()
        };
        if key == ALERTING {
            let mut kept = line.metadata.filter(|kept| kept.is_object());
            let webhook = self.cleaned::<String>("webhook_url").unwrap_or_default();
            kept.get_or_insert_with(|| json!({}))[WEBHOOK] = json!(webhook.trim());
            row.notify_via_discord_channel = Set(is_on("notify_in_channel"));
            row.notify_via_dm = Set(is_on("notify_by_message"));
            row.metadata = Set(kept);
        }
        row.update(db).await?;
        Ok(true)
    }
}

impl FormAccess for SectionLine {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page. The last three are only there for `ALERTING`.
        form.field(&TextField::text("channel_id"));
        form.field(&TextField::text("notification_role_id"));
        form.field(&BooleanField::new("notify_in_channel").checked_value("on"));
        form.field(&BooleanField::new("notify_by_message").checked_value("on"));
        form.field(&TextField::text("webhook_url"));
    }
}

impl RuniqueForm for SectionLine {}
