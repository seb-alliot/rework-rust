//! `POST /dashboard/{guild_id}/staff-management/new/grade` and `…/grades/{role_id}`: a
//! grade of the staff. `guild::staff::grade_changes` checks its pole and its clearance
//! level, gives its place to a new one, and moves its members.
use runique::{http::request::Request as Page, prelude::*, translation::t};

use entities_team::staff_role::{self, ActiveModel};
use form_shared::{
    leave_labels_to_page,
    sent_columns::{as_typed, if_saved, keep_unsent, words_or_none},
    sent_in_camel_case,
    settings_parts::{field_text, toggle},
};

const NAMED: &str = "name";
const LEVEL: &str = "level";
const DISCORD_ROLE: &str = "discord_role_id";
const COLOR: &str = "color";
const POLE: &str = "hierarchy_id";
const LEADS: &str = "is_responsable";
const CLEARANCE: &str = "clearance_level_id";

#[form(
    schema = staff_role,
    fields = [
        name, level, discord_role_id, color, hierarchy_id, is_responsable, clearance_level_id
    ]
)]
pub struct StaffGrade;

impl StaffGrade {
    pub const NAME: &'static str = "role";
    /// Why a new grade is refused without a name or a level.
    pub const INCOMPLETE: &'static str = "api.staff_grade_incomplete";
    /// The same for a grade that changes.
    pub const INVALID: &'static str = "api.payload_invalid";

    /// Makes it the form of a new grade.
    pub fn for_new_grade(&mut self) {
        asks_name_and_level(self.forms_mut(), Self::INCOMPLETE);
    }

    /// Leaves as it is what the page didn't show of the grade.
    pub fn for_change(&mut self, request: &Page) {
        keep_unsent::<Self>(self.forms_mut(), request, &[LEADS]);
    }

    /// The clearance level it asks for; `None` when the page didn't show them.
    pub fn clearance(&self) -> Option<Option<String>> {
        let form = self.forms();
        match if_saved(form, CLEARANCE, words_or_none(form, CLEARANCE)) {
            Set(level) => Some(level),
            _ => None,
        }
    }

    /// What the form writes, once it is valid, without the clearance level.
    pub fn changes(&self) -> ActiveModel {
        let form = self.forms();
        let words = |name| if_saved(form, name, words_or_none(form, name));
        let level = self.cleaned::<i32>(LEVEL).unwrap_or_default();
        let leads = self.cleaned::<bool>(LEADS).unwrap_or_default();
        ActiveModel {
            name: if_saved(form, NAMED, field_text(form, NAMED).to_string()),
            level: if_saved(form, LEVEL, level),
            discord_role_id: words(DISCORD_ROLE),
            color: words(COLOR),
            hierarchy_id: words(POLE),
            is_responsable: if_saved(form, LEADS, leads),
            ..<ActiveModel as Default>::default()
        }
    }
}

fn asks_name_and_level(form: &mut Forms, why: &str) {
    let why = t(why);
    for name in [NAMED, LEVEL] {
        if let Some(field) = form.field_mut(name) {
            field.set_required(true, Some(why.as_ref()));
        }
    }
}

impl RuniqueForm for StaffGrade {
    fn customize(form: &mut Forms) {
        as_typed(form, &[NAMED, DISCORD_ROLE, COLOR, POLE, CLEARANCE]);
        toggle(form, LEADS);
        asks_name_and_level(form, Self::INVALID);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
