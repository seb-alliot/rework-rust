//! `POST /api/dashboard/guilds/{guild_id}/recruitment/forms`: a form candidates
//! answer (`guild::recruitment_forms::create`). The route gives `guild_id`, the
//! `structure`, sent as JSON or taken from `template`, and the `api_key_id` of
//! Google Forms.
use runique::{prelude::*, translation::t};

use crate::{entities::recruitment_form, formulaires::shared::leave_labels_to_page};

#[form(schema = recruitment_form, fields = [name, description])]
pub struct NewForm;

impl NewForm {
    pub const NAME: &'static str = "new_recruitment_form";
}

impl RuniqueForm for NewForm {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(t("api.recruitment_form_name_missing").as_ref()));
        }
    }
}
