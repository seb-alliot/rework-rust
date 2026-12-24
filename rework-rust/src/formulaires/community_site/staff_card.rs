//! `PUT /api/site-admin/{guild_id}/staff-profile`: what the site's staff page
//! says of the member (`guild::community_site::staff_profile::write`).
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    entities::site_staff_profile,
    formulaires::shared::{
        leave_labels_to_page,
        settings_parts::{ON, toggle, written},
    },
};

/// In characters: the route counts them, not the units of a browser.
const LONGEST_BIO: usize = 400;

#[form(schema = site_staff_profile, fields = [bio, hidden])]
pub struct StaffCard;

impl StaffCard {
    pub const NAME: &'static str = "staff_card";

    pub fn body(&self) -> Value {
        json!({
            "bio": written(&self.form, "bio"),
            "hidden": written(&self.form, "hidden") == ON,
        })
    }
}

#[async_trait]
impl RuniqueForm for StaffCard {
    fn customize(form: &mut Forms) {
        // The page draws it with the component `toggle`.
        toggle(form, "hidden");
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "bio" {
            let sent = self.form.fields()[name].value();
            let bio: String = sent.chars().take(LONGEST_BIO).collect();
            self.add_value(name, &bio);
        }
        true
    }
}
