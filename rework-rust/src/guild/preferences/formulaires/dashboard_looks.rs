//! How the member likes their dashboard: `PUT /api/dashboard/guilds/{guild_id}/user-settings`
//! (`guild::preferences::save_preferences`). `/dashboard/{guild_id}/userSettings` keeps them in the
//! browser first, then sends them with this form.
//!
//! Never `save`: it writes one row, and the looks go on every server.
use runique::prelude::{
    serde_json::{self, Map, Value, json},
    *,
};

use base_database::db::set_if_present;
use base_scheduling::time_zones;
use base_web::request::keep_sent_null;
use entities_settings::dashboard_user_settings::{self, ActiveModel};
use form_shared::{
    leave_labels_to_page, sent_in_camel_case,
    settings_parts::{ON, field_text, toggle},
};

const CUSTOM_THEME: &str = "customTheme";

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

    /// What the page sent, as `guild::preferences::save_preferences` reads it: a look the
    /// member never picked is left as it is.
    pub fn sent(&self) -> Value {
        let form = &self.form;
        let zone = Some(field_text(form, "timezone")).filter(|zone| !zone.is_empty());
        let mut looks = Map::from_iter([
            (
                "compactMode".to_string(),
                json!(field_text(form, "compact_mode") == ON),
            ),
            ("timezone".to_string(), json!(zone)),
        ]);
        for (column, name) in [
            ("theme_id", "themeId"),
            ("accent_color", "accentColor"),
            ("sidebar_behavior", "sidebarBehavior"),
        ] {
            let picked = field_text(form, column);
            if !picked.is_empty() {
                looks.insert(name.to_string(), json!(picked));
            }
        }
        if let Ok(colors) = serde_json::from_str(field_text(form, CUSTOM_THEME)) {
            looks.insert(CUSTOM_THEME.to_string(), colors);
        }
        Value::Object(looks)
    }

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
        toggle(form, "compact_mode");
        form.field(&TextField::plaintext(CUSTOM_THEME));
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["theme_id", "accent_color", "sidebar_behavior"] {
            form.field_required(name, false);
        }
    }
}
