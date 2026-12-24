//! `PATCH /api/dashboard/guilds/{guild_id}/staff/{staff_user_id}/clearances`:
//! the clearance of a member of the staff (`guild::staff::clearances::change`,
//! which leaves out the levels and the poles the server doesn't have).
//! `poleClearances` goes as JSON: a level by pole.
use runique::prelude::*;

use crate::{
    entities::staff_member,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = staff_member, fields = [general_clearance_id, pole_clearances])]
pub struct MemberClearances;

impl MemberClearances {
    pub const NAME: &'static str = "clearances";
}

impl RuniqueForm for MemberClearances {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field_required("pole_clearances", false);
    }
}
