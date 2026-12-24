//! `POST /api/dashboard/guilds/{guild_id}/tutoring/items`: what a newcomer has
//! to reach (`guild::tutoring::objectives::write`, which gives `guild_id`). The
//! `id` of the body names the one to change.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::{format::is_discord_id, sent_values::cut},
    entities::tutoring_item,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

/// As the bot writes it.
const USUAL_CATEGORY: &str = "Général";

/// What is longer is cut.
const LONGEST: [(&str, usize); 5] = [
    ("title", 200),
    ("category", 80),
    ("description", 1000),
    ("grade", 80),
    ("grant_dashboard_section", 60),
];

#[form(
    schema = tutoring_item,
    fields = [
        title, category, description, sort_order, hierarchy_id, grade, grant_role_ids,
        grant_dashboard_section
    ]
)]
pub struct Objective;

impl Objective {
    pub const NAME: &'static str = "objective";
}

#[async_trait]
impl RuniqueForm for Objective {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(title) = form.field_mut("title") {
            let why = t("api.tutoring_objective_title_missing");
            title.set_required(true, Some(why.as_ref()));
        }
        for name in ["category", "sort_order"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, longest)) = LONGEST.iter().find(|(text, _)| *text == name) {
            let text = self.cleaned::<String>(name).unwrap_or_default();
            let text = match cut(&text, *longest) {
                "" if name == "category" => USUAL_CATEGORY,
                text => text,
            };
            self.add_value(name, text);
        } else if name == "grant_role_ids" {
            if let Some(mut roles) = self.cleaned::<Vec<String>>(name) {
                roles.retain(|role_id| is_discord_id(role_id));
                self.add_value(name, &json!(roles).to_string());
            } else {
                // Without a list, `save` leaves the roles as they are.
                self.add_value(name, "").disabled(name, true);
            }
        }
        true
    }
}
