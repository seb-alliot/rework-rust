//! `POST /dashboard/{guild_id}/recruitment/google-forms`: a form of Google whose answers
//! come in as candidatures (`guild::recruitment_forms::create`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use entities_questionnaires::recruitment_form;
use form_shared::{leave_labels_to_page, settings_parts::field_text};

#[form(schema = recruitment_form, fields = [name, description])]
pub struct NewForm;

impl NewForm {
    pub const NAME: &'static str = "new_recruitment_form";

    /// What the route reads. `questions`: those it starts with.
    pub fn body(&self, questions: Value) -> Value {
        let name = field_text(&self.form, "name");
        let description = field_text(&self.form, "description");
        let mut body = json!({
            "template": "google",
            "name": name,
            "structure": {
                "title": name,
                "description": description,
                "type": "google",
                "fields": questions,
            },
        });
        if !description.is_empty() {
            body["description"] = json!(description);
        }
        body
    }
}

impl RuniqueForm for NewForm {
    fn customize(form: &mut Forms) {
        for name in ["name", "description"] {
            form.field(&TextField::plaintext(name));
        }
        leave_labels_to_page(form);
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(t("api.recruitment_form_name_missing").as_ref()));
        }
    }
}
