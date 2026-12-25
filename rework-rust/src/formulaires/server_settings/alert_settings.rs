//! `POST /dashboard/{guild_id}/alerts`: who opens the dashboard, where the bot
//! raises its alerts and what it reports
//! (`pages::dashboard::configuration::alert_settings`).
use runique::{prelude::*, translation::t};
use sea_orm::ActiveValue::Unchanged;

use base::common::writing::format::discord_id_in;
use entities_settings::dashboard_settings;

#[form(
    schema = dashboard_settings,
    fields = [cloud_backup, debug_log, email_enabled, email, kill_switch_enabled]
)]
pub struct AlertSettings;

/// The columns of the server the page writes too, with the names of their texts.
const PLACES: [(&str, &str); 3] = [
    ("moderator_role_id", "nset_moderator_role_placeholder"),
    ("status_check_channel_id", "nset_channel_placeholder"),
    ("log_channel_id", "nset_log_channel_placeholder"),
];

const SWITCHES: [(&str, &str); 4] = [
    ("cloud_backup", "nset_cloud_backup_label"),
    ("debug_log", "nset_debug_label"),
    ("email_enabled", "nset_email_label"),
    ("kill_switch_enabled", "nset_kill_switch_label"),
];

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl AlertSettings {
    pub const NAME: &'static str = "alert_settings";
    pub const MODERATOR_ROLE: &'static str = "moderator_role_id";
    pub const ALERT_CHANNEL: &'static str = "status_check_channel_id";
    pub const LOG_CHANNEL: &'static str = "log_channel_id";

    /// Gives the lists their choices, as `(id, name)`.
    pub fn offer(&mut self, roles: Vec<(String, String)>, channels: Vec<(String, String)>) {
        let form = self.forms_mut();
        form.field_choices(Self::MODERATOR_ROLE, "", roles);
        form.field_choices(Self::ALERT_CHANNEL, "", channels.clone());
        form.field_choices(Self::LOG_CHANNEL, "", channels);
    }

    /// The channel or the role chosen as `name`, if any.
    pub fn place(&self, name: &str) -> Option<String> {
        discord_id_in(&self.cleaned::<String>(name)?)
    }

    /// Writes what the dashboard keeps for the server `guild_id`, whose row is
    /// there. Not `save`, which would leave the address when it is emptied.
    pub async fn write<C: ConnectionTrait>(&self, db: &C, guild_id: &str) -> Result<(), DbErr> {
        let is_on = |name: &str| self.cleaned::<bool>(name).unwrap_or_default();
        dashboard_settings::ActiveModel {
            guild_id: Unchanged(guild_id.to_string()),
            email: Set(self.cleaned("email").unwrap_or_default()),
            email_enabled: Set(is_on("email_enabled")),
            cloud_backup: Set(is_on("cloud_backup")),
            debug_log: Set(is_on("debug_log")),
            kill_switch_enabled: Set(is_on("kill_switch_enabled")),
            ..Default::default()
        }
        .update(db)
        .await?;
        Ok(())
    }
}

#[async_trait]
impl RuniqueForm for AlertSettings {
    fn customize(form: &mut Forms) {
        for (name, label) in SWITCHES {
            form.field_label(name, "")
                .field_required(name, false)
                .field_attr(name, "aria-label", &text(label));
        }
        form.field(&TextField::email("email"));
        form.field_placeholder("email", &text("nset_email_placeholder"))
            .field_attr("email", "autocomplete", "email");
        for (name, placeholder) in PLACES {
            form.field(&ChoiceField::new(name));
            form.field_placeholder(name, &text(placeholder))
                .field_attr(name, "data-searchable-select", "")
                .field_attr(name, "data-clearable", "")
                .field_attr(name, "data-placeholder", &text(placeholder))
                .field_attr(name, "data-show-id", "false")
                .field_attr(name, "data-no-result", &text("member_search_no_results"))
                .field_attr(name, "data-clear-label", &text("member_search_clear"));
        }
        for name in [Self::MODERATOR_ROLE, Self::LOG_CHANNEL] {
            form.field_attr(name, "aria-describedby", &format!("{name}-help"));
        }
    }
}
