//! `POST /api/dashboard/guilds/{guild_id}/custom-forms/{form_id}/duplicate`:
//! the name of a copy (`guild::custom_forms::duplicate`). The rest is that of the
//! form copied.
use runique::{prelude::*, translation::t};

use crate::{entities::custom_form, formulaires::shared::leave_labels_to_page};

#[form(schema = custom_form, fields = [name])]
pub struct FormCopy;

impl FormCopy {
    /// Not `form`: `{form_id}` would be taken for the row to change.
    pub const NAME: &'static str = "form_copy";
}

impl RuniqueForm for FormCopy {
    fn customize(form: &mut Forms) {
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(&t("api.custom_form_name_missing")));
        }
        leave_labels_to_page(form);
    }
}
