//! `POST /dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/accept`: who
//! joins the staff, where they start and who tutors them.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::written;

const FIELDS: [&str; 4] = ["tutorUserId", "hierarchyId", "hierarchyGrade", "reason"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AcceptedCandidate {
    pub form: Forms,
}

impl AcceptedCandidate {
    pub const NAME: &'static str = "accepted_candidate";

    /// What the bot reads: a place left empty isn't sent.
    pub fn body(&self) -> Value {
        let mut body = json!({ "action": "oral_pass", "reason": written(&self.form, "reason") });
        for name in ["hierarchyId", "hierarchyGrade"] {
            let picked = written(&self.form, name);
            if !picked.is_empty() {
                body[name] = json!(picked);
            }
        }
        body
    }

    /// The tutor, given once the candidate is in the staff.
    pub fn tutor(&self) -> Option<Value> {
        let tutor = written(&self.form, "tutorUserId");
        (!tutor.is_empty()).then(|| json!({ "action": "assign_tutor", "tutorUserId": tutor }))
    }
}

impl FormAccess for AcceptedCandidate {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in FIELDS {
            form.field(&TextField::plaintext(name));
        }
    }
}

#[async_trait]
impl RuniqueForm for AcceptedCandidate {}
