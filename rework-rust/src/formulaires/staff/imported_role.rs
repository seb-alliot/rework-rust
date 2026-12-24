//! `POST …/staff/hierarchies/{id}/import-roles`: gives a grade to everyone who
//! has a Discord role. The bot's route (`leadership/staff.ts`). The page gives
//! the roles and the grades to choose from with `Forms::field_choices`.
use runique::{prelude::*, translation::t};

use crate::{entities::staff_member_hierarchy_grade, formulaires::shared::leave_labels_to_page};

#[form(schema = staff_member_hierarchy_grade, fields = [grade])]
pub struct ImportedRole;

impl ImportedRole {
    pub const NAME: &'static str = "imported_role";
}

impl RuniqueForm for ImportedRole {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        for (name, ask) in [
            ("grade", "dashboard.sm_option_choose_grade"),
            // By the name the route reads: the role chooses the members, it
            // isn't kept.
            ("discordRoleId", "dashboard.sm_option_choose_role"),
        ] {
            let mut choice = ChoiceField::new(name);
            let why = t("dashboard.common_reason_fill_field");
            choice.set_required(true, Some(why.as_ref()));
            form.field(&choice);
            form.field_placeholder(name, &t(ask));
        }
    }
}
