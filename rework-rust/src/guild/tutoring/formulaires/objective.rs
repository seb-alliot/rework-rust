//! `POST /dashboard/{guild_id}/tutoring/programs/objectives/{item_id}`: what a
//! newcomer has to reach (`guild::tutoring::objectives::save_objective`).
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use base::common::web::sent_values::cut_text;
use entities_team::tutoring_item;
use form_shared::{
    leave_labels_to_page, sent_in_camel_case,
    settings_parts::{field_text, id_sent, ids_sent, several_ids},
};

/// The roles given once it is reached.
const ROLES: &str = "grantRoleIds";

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
        title, category, description, hierarchy_id, grade, grant_dashboard_section
    ]
)]
pub struct Objective;

impl Objective {
    pub const NAME: &'static str = "objective";

    /// What the route reads, but the id and the place of the objective.
    pub fn body(&self) -> Map<String, Value> {
        let form = &self.form;
        Map::from_iter([
            ("title".to_string(), json!(field_text(form, "title"))),
            ("category".to_string(), json!(field_text(form, "category"))),
            ("description".to_string(), id_sent(form, "description")),
            ("hierarchyId".to_string(), id_sent(form, "hierarchy_id")),
            ("grade".to_string(), id_sent(form, "grade")),
            (
                "grantDashboardSection".to_string(),
                id_sent(form, "grant_dashboard_section"),
            ),
            (ROLES.to_string(), json!(ids_sent(form, ROLES))),
        ])
    }
}

#[async_trait]
impl RuniqueForm for Objective {
    fn customize(form: &mut Forms) {
        for (name, _) in LONGEST {
            form.field(&TextField::plaintext(name));
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        several_ids(form, ROLES);
        if let Some(title) = form.field_mut("title") {
            let why = t("api.tutoring_objective_title_missing");
            title.set_required(true, Some(why.as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, longest)) = LONGEST.iter().find(|(text, _)| *text == name) {
            let text = cut_text(field_text(&self.form, name), *longest).to_string();
            if text.is_empty() && name == "category" {
                // An objective without a step goes in the usual one.
                self.add_value(name, &t("dashboard.tu_step_default"));
            } else {
                self.add_value(name, &text);
            }
        }
        true
    }
}
