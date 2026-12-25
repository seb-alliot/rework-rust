//! How the member likes their dashboard: `PUT /api/dashboard/guilds/{guild_id}/user-settings`
//! (`guild::preferences::save_preferences`). `/dashboard/{guild_id}/userSettings` keeps them in the
//! browser first, and its script sends them there in JSON.
//!
//! Never `save`: it writes one row, and the looks go on every server.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use base::common::{
    database::db::set_if_present, scheduling::time_zones, web::request::keep_sent_null,
};
use entities_settings::dashboard_user_settings::{self, ActiveModel};
use form_shared::{leave_labels_to_page, sent_in_camel_case};

/// `custom_theme` goes with them, as JSON.
#[form(
    schema = dashboard_user_settings,
    fields = [theme_id, accent_color, sidebar_behavior, compact_mode, timezone]
)]
pub struct DashboardLooks;

/// The looks sent, the others stay.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Sent {
    theme_id: Option<String>,
    custom_theme: Option<Value>,
    accent_color: Option<String>,
    sidebar_behavior: Option<String>,
    compact_mode: Option<bool>,
    /// `null` goes back to the browser's time zone, as one that doesn't exist.
    #[serde(deserialize_with = "keep_sent_null")]
    timezone: Option<Value>,
}

impl DashboardLooks {
    pub const NAME: &'static str = "dashboard_looks";

    /// What `sent` changes of the looks.
    pub fn read(sent: &Value) -> Result<ActiveModel, serde_json::Error> {
        let looks = Sent::deserialize(sent)?;
        Ok(ActiveModel {
            theme_id: set_if_present(looks.theme_id),
            custom_theme: set_if_present(looks.custom_theme.map(Some)),
            accent_color: set_if_present(looks.accent_color),
            sidebar_behavior: set_if_present(looks.sidebar_behavior),
            compact_mode: set_if_present(looks.compact_mode),
            timezone: set_if_present(looks.timezone.as_ref().map(time_zones::known)),
            ..Default::default()
        })
    }
}

impl RuniqueForm for DashboardLooks {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["theme_id", "accent_color", "sidebar_behavior"] {
            form.field_required(name, false);
        }
    }
}
