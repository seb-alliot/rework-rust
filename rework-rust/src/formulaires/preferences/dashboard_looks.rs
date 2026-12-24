//! `PUT /api/dashboard/guilds/{guild_id}/user-settings`: how the member likes
//! their dashboard (`guild::preferences::write`). `bentoLayout`, `customTheme`
//! and `homeTodoPrefs` go as JSON, and stay with the route.
//!
//! Never `save`: it writes one row, and the looks go on every server.
use runique::prelude::{serde_json::Value, *};

use crate::{
    entities::dashboard_user_settings as settings,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
    guild::timezone,
};

#[form(
    schema = settings,
    fields = [
        theme_id, accent_color, sidebar_behavior, compact_mode, timezone
    ]
)]
pub struct DashboardLooks;

impl DashboardLooks {
    pub const NAME: &'static str = "dashboard_looks";
}

#[async_trait]
impl RuniqueForm for DashboardLooks {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["theme_id", "accent_color", "sidebar_behavior"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        // One that doesn't exist: the browser's.
        if name == "timezone"
            && let Some(zone) = self.cleaned::<String>(name)
            && timezone::known(&Value::from(zone)).is_none()
        {
            self.add_value(name, "");
        }
        true
    }
}
