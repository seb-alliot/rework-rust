//! `POST /dashboard/{guild_id}/staff-management/poles/{pole_id}/import`: gives a grade of
//! a pole to everyone who has a Discord role. The bot writes it (`leadership/staff.ts`)
//! and says why it refuses.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use entities_team::staff_member_hierarchy_grade;
use form_shared::{leave_labels_to_page, sent_columns::as_typed, settings_parts::field_text};

const GRADE: &str = "grade";
/// By the name the bot reads: the role chooses the members, it isn't kept.
const DISCORD_ROLE: &str = "discordRoleId";

#[form(schema = staff_member_hierarchy_grade, fields = [grade])]
pub struct ImportedRole;

impl ImportedRole {
    pub const NAME: &'static str = "imported_role";

    /// What the bot reads.
    pub fn body(&self) -> Map<String, Value> {
        let sent = |name: &str| (name.to_string(), json!(field_text(self.forms(), name)));
        Map::from_iter([sent(DISCORD_ROLE), sent(GRADE)])
    }
}

impl RuniqueForm for ImportedRole {
    fn customize(form: &mut Forms) {
        as_typed(form, &[GRADE, DISCORD_ROLE]);
        leave_labels_to_page(form);
    }
}
