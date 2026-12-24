//! `PATCH /api/dashboard/guilds/{guild_id}/custom-forms/{form_id}`: which
//! accepted applications count towards the limit that closes a form. The bot's
//! route (`customForms.ts`), which takes the other settings of a form too.
use runique::{prelude::*, translation::t};

use crate::{
    entities::custom_form,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = custom_form, fields = [accepted_cap_mode])]
pub struct AcceptedCapMode;

impl AcceptedCapMode {
    /// `save` changes the form of the address, `{form_id}`.
    pub const NAME: &'static str = "form";
}

impl RuniqueForm for AcceptedCapMode {
    fn customize(form: &mut Forms) {
        form.field(
            &ChoiceField::new("accepted_cap_mode")
                .add_choice("RESET", &t("dashboard.cf_autoclose_mode_reset"))
                .add_choice("TOTAL", &t("dashboard.cf_autoclose_mode_total"))
                .required(),
        );
        let what = t("dashboard.cf_autoclose_title");
        form.field_attr("accepted_cap_mode", "aria-label", &what);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
