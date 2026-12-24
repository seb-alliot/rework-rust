//! What is written about one tutoring, under the names the bot reads: it opens a
//! tutoring, notes an objective, a report and the decision, which give roles or tell
//! someone on Discord, and holds their rules.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{
    ON, field_text, id_sent, ids_sent, numbers_sent, several_ids, toggle, whole_number_field,
};

const DURATION: &str = "plannedDurationDays";
const MISSIONS: &str = "withMissions";
const MODULES: &str = "unlockFeatureKeys";
/// Closes a tutoring before the days it should last.
const FORCE: &str = "force";

/// A tutoring to open.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewTutoring {
    pub form: Forms,
}

/// Where the newcomer is with an objective.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ObjectiveProgress {
    pub form: Forms,
}

/// What the newcomer is given to do: a card of their list.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewMission {
    pub form: Forms,
}

/// What the tutor says of the newcomer.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TutorReport {
    pub form: Forms,
}

/// How the tutoring ends.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TutoringDecision {
    pub form: Forms,
}

impl NewTutoring {
    pub const NAME: &'static str = "new_tutoring";

    pub fn body(&self) -> Value {
        let form = &self.form;
        let duration = numbers_sent(form, &[DURATION]).remove(DURATION);
        json!({
            "staffMemberId": field_text(form, "staffMemberId"),
            "mentorId": id_sent(form, "mentorId"),
            "hierarchyId": id_sent(form, "hierarchyId"),
            "targetGrade": id_sent(form, "targetGrade"),
            DURATION: duration,
            MISSIONS: field_text(form, MISSIONS) == ON,
            MODULES: ids_sent(form, MODULES),
        })
    }
}

impl ObjectiveProgress {
    pub const NAME: &'static str = "objective_progress";

    pub fn body(&self) -> Value {
        json!({ "state": field_text(&self.form, "state") })
    }
}

impl NewMission {
    pub const NAME: &'static str = "new_mission";

    pub fn body(&self) -> Value {
        json!({ "title": field_text(&self.form, "title") })
    }
}

impl TutorReport {
    pub const NAME: &'static str = "tutor_report";

    pub fn body(&self) -> Value {
        json!({
            "type": field_text(&self.form, "type"),
            "content": field_text(&self.form, "content"),
        })
    }
}

impl TutoringDecision {
    pub const NAME: &'static str = "tutoring_decision";

    pub fn passes(&self) -> bool {
        field_text(&self.form, "status") == "PASSED"
    }

    pub fn body(&self) -> Value {
        json!({
            "status": field_text(&self.form, "status"),
            "notes": id_sent(&self.form, "notes"),
            FORCE: field_text(&self.form, FORCE) == ON,
        })
    }
}

impl FormAccess for NewTutoring {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["staffMemberId", "mentorId", "hierarchyId", "targetGrade"] {
            form.field(&TextField::plaintext(name));
        }
        whole_number_field(form, DURATION, 1, Some(365));
        toggle(form, MISSIONS);
        several_ids(form, MODULES);
    }
}

impl FormAccess for ObjectiveProgress {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("state"));
    }
}

impl FormAccess for NewMission {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("title"));
    }
}

impl FormAccess for TutorReport {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["type", "content"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl FormAccess for TutoringDecision {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["status", "notes", FORCE] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for NewTutoring {}
impl RuniqueForm for ObjectiveProgress {}
impl RuniqueForm for NewMission {}
impl RuniqueForm for TutorReport {}
impl RuniqueForm for TutoringDecision {}
