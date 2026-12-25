//! `POST /dashboard/{guild_id}/staff-management/members/{user_id}/levels`: how far a
//! member of the staff is trusted, in general and in each pole.
//! `guild::staff::clearances` leaves out the levels and the poles the server doesn't have.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use entities_team::staff_member;
use form_shared::{
    leave_labels_to_page,
    sent_columns::{as_typed, words_or_none},
    sent_in_camel_case,
    settings_parts::field_text,
};

use super::named_with;

const GENERAL: &str = "general_clearance_id";
const BY_POLE: &str = "pole_clearances";
/// What the names of the choices of the poles start with; the id of the pole follows.
const POLE_CHOICE: &str = "poleClearances.";

#[form(schema = staff_member, fields = [general_clearance_id, pole_clearances])]
pub struct MemberClearances;

impl MemberClearances {
    pub const NAME: &'static str = "clearances";
    /// How the page sends the general level.
    pub const GENERAL: &'static str = "generalClearanceId";

    /// Gathers the levels chosen pole by pole. `sent`: what the browser sent, whose
    /// token was checked.
    pub fn with_poles(&mut self, sent: &StrMap) {
        let poles = Value::Object(named_with(sent, POLE_CHOICE));
        self.add_value(BY_POLE, &poles.to_string());
    }

    /// The general level, `None` for none.
    pub fn general(&self) -> Option<String> {
        words_or_none(self.forms(), GENERAL)
    }

    /// A level by pole.
    pub fn by_pole(&self) -> Value {
        serde_json::from_str(field_text(self.forms(), BY_POLE)).unwrap_or_default()
    }
}

impl RuniqueForm for MemberClearances {
    fn customize(form: &mut Forms) {
        as_typed(form, &[GENERAL]);
        form.field_required(BY_POLE, false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
