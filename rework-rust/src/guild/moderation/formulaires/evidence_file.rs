//! `POST /security/sanctions/evidence/files`: a file attached to a sanction, or waiting
//! for its report. `written_reports::evidence_files::add` checks it and keeps it.
use runique::{
    forms::fields::BinaryField,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use entities_sanctions::sanction_evidence_file;
use form_shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case};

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
/// The largest file kept.
const LARGEST: u64 = 10 * 1024 * 1024;

#[form(schema = sanction_evidence_file, fields = [mime_type, sanction_id, file_name])]
pub struct EvidenceFile;

impl EvidenceFile {
    pub const NAME: &'static str = "file";

    /// The file, as `evidence_files::add` takes it: `finalize` wrote its bytes in base64.
    pub fn as_sent(&self) -> Value {
        let sent = |name: &str| self.form.fields()[name].value();
        json!({
            "sanctionId": sent("sanction_id"),
            "fileName": sent("file_name"),
            "mimeType": sent("mime_type"),
            "data": sent("data"),
        })
    }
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
        form.field(&BinaryField::new("data").max_size(LARGEST).required());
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
