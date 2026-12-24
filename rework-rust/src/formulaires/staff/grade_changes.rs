//! `PATCH /api/dashboard/guilds/{guild_id}/staff/roles/{role_id}`: what changes
//! on a grade (`guild::staff::grade_changes::change`, which checks its pole and
//! its clearance level, and moves its members).
use runique::{prelude::*, translation::t};

use crate::{
    entities::staff_role,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(
    schema = staff_role,
    fields = [
        name, level, discord_role_id, color, hierarchy_id, is_responsable, sort_order,
        clearance_level_id
    ]
)]
pub struct GradeChanges;

impl GradeChanges {
    pub const NAME: &'static str = "role";
}

impl RuniqueForm for GradeChanges {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["name", "level", "sort_order"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t("api.payload_invalid").as_ref()));
            }
        }
    }
}
