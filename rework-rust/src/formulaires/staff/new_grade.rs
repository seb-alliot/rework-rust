//! `POST /api/dashboard/guilds/{guild_id}/staff/roles`: a grade of the staff
//! (`guild::staff::grade_changes::add`, which gives `guild_id` and `sort_order`,
//! and checks its pole and its clearance level).
use runique::{prelude::*, translation::t};

use crate::{
    entities::staff_role,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(
    schema = staff_role,
    fields = [
        name, level, discord_role_id, color, hierarchy_id, is_responsable, clearance_level_id
    ]
)]
pub struct NewGrade;

impl NewGrade {
    pub const NAME: &'static str = "new_grade";
}

impl RuniqueForm for NewGrade {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["name", "level"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t("api.staff_grade_incomplete").as_ref()));
            }
        }
    }
}
