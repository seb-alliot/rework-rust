//! A picture of the announcements, as their page reads it.
use runique::prelude::*;

use super::media::extension_of;
use base_writing::format::iso_date;

/// A picture without its bytes.
pub(super) struct Picture {
    pub(super) id: String,
    pub(super) token: String,
    pub(super) file_name: String,
    pub(super) kind: String,
    pub(super) size: i32,
    pub(super) uploaded_by: String,
    pub(super) usage_count: i32,
    pub(super) created_at: NaiveDateTime,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownPicture {
    id: String,
    file_name: String,
    mime_type: String,
    size: i32,
    url: String,
    uploaded_by: String,
    usage_count: i32,
    created_at: String,
}

impl Picture {
    pub(super) fn shown(self, api: &str) -> ShownPicture {
        // Discord guesses from the address that it is a picture.
        let extension = extension_of(&self.kind).unwrap_or("png");
        ShownPicture {
            url: format!(
                "{api}/api/public/broadcast-media/{}.{extension}",
                self.token
            ),
            id: self.id,
            file_name: self.file_name,
            mime_type: self.kind,
            size: self.size,
            uploaded_by: self.uploaded_by,
            usage_count: self.usage_count,
            created_at: iso_date(&self.created_at),
        }
    }
}
