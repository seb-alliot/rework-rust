//! `POST /api/admin/broadcast/media`: a picture kept for the announcements
//! (`administration::communication::broadcast::media::add`). The route reads the picture
//! itself, `data`, which comes in base64, alone or in a `data:` address.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use base::common::web::sent_values::cut_text;
use entities_kotbo_admin::broadcast_media;
use form_shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case};

/// The pictures Discord shows, with their extension.
const KINDS: [(&str, &str); 4] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
];
const LONGEST_NAME: usize = 120;

#[form(schema = broadcast_media, fields = [mime_type, file_name])]
pub struct BroadcastPicture;

impl BroadcastPicture {
    pub const NAME: &'static str = "broadcast_picture";
}

#[async_trait]
impl RuniqueForm for BroadcastPicture {
    fn customize(form: &mut Forms) {
        if let Some(kind) = form.field_mut("mime_type") {
            kind.set_required(true, Some(&t("api.evidence_file_missing_fields")));
        }
        form.field_required("file_name", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "mime_type" => {
                let asked = sent.to_lowercase();
                if !KINDS.into_iter().any(|(kind, _)| kind == asked) {
                    let why = tf("api.broadcast_media_type_refused", &[asked]);
                    return refuse_saying(self.forms_mut(), name, why);
                }
                asked
            }
            // Without what an address or a header would misread.
            "file_name" => {
                let is_kept =
                    |c: &char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ' ');
                let kept: String = sent.chars().filter(is_kept).collect();
                cut_text(&kept, LONGEST_NAME).to_string()
            }
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }

    /// A picture without a name takes one from its type.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let kind = self.cleaned::<String>("mime_type").unwrap_or_default();
        let known = KINDS.into_iter().find(|(known, _)| *known == kind);
        if let (None, Some((_, extension))) = (self.cleaned::<String>("file_name"), known) {
            self.add_value("file_name", &format!("image.{extension}"));
        }
        Ok(())
    }
}
