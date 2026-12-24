//! `POST /dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/notes`: what
//! the staff writes about a candidate, saved when its field is left.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    entities::recruitment_candidature,
    formulaires::shared::{leave_labels_to_page, settings_parts::written},
};

#[form(schema = recruitment_candidature, fields = [notes])]
pub struct CandidatureNotes;

impl CandidatureNotes {
    pub const NAME: &'static str = "candidature_notes";

    /// What the bot reads: it asks for the status again.
    pub fn body(&self) -> Value {
        json!({
            "action": "status_update",
            "status": written(&self.form, "status"),
            "notes": self.cleaned::<String>("notes").unwrap_or_default(),
        })
    }
}

#[async_trait]
impl RuniqueForm for CandidatureNotes {
    fn customize(form: &mut Forms) {
        form.field(&TextField::plaintext("notes"));
        form.field(&HiddenField::new("status"));
        leave_labels_to_page(form);
    }
}
