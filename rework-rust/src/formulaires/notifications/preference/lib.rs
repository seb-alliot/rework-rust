//! `PUT /api/dashboard/notifications/preferences`: how the member hears of a
//! kind of news (`notifications::preferences::save_preferences`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use entities_settings::notification_preference;
use form_shared::{
    leave_labels_to_page, refuse,
    settings_parts::{ON, field_text, toggle},
};
use notification_categories::is_category;

const INVALID: &str = "api.preference_invalid";

#[form(schema = notification_preference, fields = [category, dashboard, dm, digest])]
pub struct NotificationPreference;

impl NotificationPreference {
    pub const NAME: &'static str = "preference";

    /// The preference, as `notifications::preferences::save_preferences` reads it.
    pub fn sent(&self) -> Value {
        let is_on = |name: &str| field_text(&self.form, name) == ON;
        json!({
            "category": field_text(&self.form, "category"),
            "dashboard": is_on("dashboard"),
            "dm": is_on("dm"),
            "digest": is_on("digest"),
        })
    }
}

#[async_trait]
impl RuniqueForm for NotificationPreference {
    fn customize(form: &mut Forms) {
        // Boxes of the component `toggle`.
        for name in ["dashboard", "dm", "digest"] {
            toggle(form, name);
        }
        leave_labels_to_page(form);
        if let Some(category) = form.field_mut("category") {
            category.set_required(true, Some(&t(INVALID)));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        name != "category" || is_category(sent) || refuse(self.forms_mut(), name, INVALID)
    }

    /// The digest takes the place of the private messages.
    async fn clean(&mut self) -> Result<(), StrMap> {
        if self.cleaned::<bool>("dm") != Some(true) {
            self.add_value("digest", "false");
        }
        Ok(())
    }
}
