//! `PATCH /api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}`: what
//! changes on a form (`guild::recruitment_forms::change`).
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use crate::{
    entities::recruitment_form,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const INVALID: &str = "api.recruitment_form_invalid";

#[form(schema = recruitment_form, fields = [name, description, structure, is_active])]
pub struct FormChanges;

impl FormChanges {
    /// `save` changes the form of the address, `{form_id}`.
    pub const NAME: &'static str = "form";
}

#[async_trait]
impl RuniqueForm for FormChanges {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field_required("name", false);
        if let Some(structure) = form.field_mut("structure") {
            structure.set_required(true, Some(t(INVALID).as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let is_refused = name == "structure"
            && self
                .cleaned::<Value>(name)
                .is_some_and(|structure| !structure.is_object());
        !is_refused || refuse(&mut self.form, name, INVALID)
    }
}
