//! `POST /dashboard/{guild_id}/channel-health/alerts/{alert_id}`: what was done
//! about an alert (`pages::dashboard::configuration::channel_health`). The page
//! sends it as `action`.
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_database::db::now;
use entities_channels::{
    channel_health_alert, channel_health_alert as alert,
    channel_health_alert::ChannelHealthAlertStatus as AlertStatus,
};
use form_shared::{leave_labels_to_page, name_field_as, refuse};

const DECISIONS: [&str; 2] = ["APPLIED", "DISMISSED"];
const INVALID: &str = "api.channel_health_action_invalid";

#[form(schema = channel_health_alert, fields = [status])]
pub struct ResolvedAlert;

impl ResolvedAlert {
    pub const NAME: &'static str = "resolved_alert";

    /// Whether the suggestion is to be done, rather than left aside.
    pub fn is_applied(&self) -> bool {
        self.cleaned_enum::<AlertStatus>("status") == Some(AlertStatus::Applied)
    }

    /// Writes the decision `member_id` took on the alert `alert_id` of the server
    /// `guild_id`; `false` when it has none of this name: another server's alert
    /// could be resolved from here otherwise.
    pub async fn resolve(
        &self,
        db: &ADb,
        guild_id: &str,
        alert_id: &str,
        member_id: &str,
    ) -> Result<bool, DbErr> {
        let Some(status) = self.cleaned_enum::<AlertStatus>("status") else {
            return Ok(false);
        };
        let at = now();
        let resolved = alert::Entity::update_many()
            .set(alert::ActiveModel {
                status: Set(status),
                resolved_by: Set(Some(member_id.to_string())),
                resolved_at: Set(Some(at)),
                updated_at: Set(at),
                ..Default::default()
            })
            .filter(alert::Column::Id.eq(alert_id))
            .filter(alert::Column::GuildId.eq(guild_id))
            .exec(db)
            .await?;
        Ok(resolved.rows_affected > 0)
    }
}

#[async_trait]
impl RuniqueForm for ResolvedAlert {
    fn customize(form: &mut Forms) {
        if let Some(status) = form.field_mut("status") {
            status.set_required(true, Some(&t(INVALID)));
        }
        leave_labels_to_page(form);
        name_field_as(form, "status", "action");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "status"
            || DECISIONS.contains(&self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, INVALID)
    }
}
