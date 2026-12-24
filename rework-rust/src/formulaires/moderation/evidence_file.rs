//! `POST /api/dashboard/guilds/{guild_id}/sanctions/evidence-files`: a file
//! attached to a sanction (`guild::moderation::evidence_files::add`). The file
//! itself comes in base64: the handler reads it, and gives `size` and `data`
//! with `add_value`.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use crate::{
    entities::sanction_evidence_file,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const KINDS: [&str; 8] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "application/pdf",
    "video/mp4",
    "video/webm",
    "video/quicktime",
];
const USUAL_NAME: &str = "unnamed_file";

#[form(schema = sanction_evidence_file, fields = [mime_type, sanction_id, file_name])]
pub struct EvidenceFile;

impl EvidenceFile {
    pub const NAME: &'static str = "file";
}

#[async_trait]
impl RuniqueForm for EvidenceFile {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(kind) = form.field_mut("mime_type") {
            kind.set_required(true, Some(&t("api.evidence_file_missing_fields")));
        }
        form.field_required("file_name", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value().to_string();
        match name {
            "mime_type" if !KINDS.contains(&sent.as_str()) => {
                let why = tf("api.evidence_file_type_refused", &[&sent]);
                return refuse_saying(self.forms_mut(), name, why);
            }
            "file_name" if sent.is_empty() => {
                self.add_value(name, USUAL_NAME);
            }
            _ => {}
        }
        true
    }
}
