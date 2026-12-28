//! The images a page of the studio draws, for the bot to put on Discord:
//! `POST /dashboard/{guild_id}/studio/emojis/add`, `…/studio/role-icon` and
//! `/dashboard/{guild_id}/stickers/add`. They come in base64, as the bot takes them: it
//! checks what they are and what they weigh, and says why it refuses.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{field_text, ids_sent};

const IMAGE: &str = "data";
const KIND: &str = "mimeType";
const CALLED: &str = "name";
const ROLE: &str = "roleId";
const TAGS: &str = "tags";
/// The tool that drew the emojis.
const TOOL: &str = "tool";

/// Written by the script of the page.
fn sent_fields(form: &mut Forms, names: &[&str]) {
    for name in names {
        form.field(&TextField::plaintext(name));
    }
}

/// The emojis of a row, or one alone: a name and an image for each, in the same order.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct DrawnEmojis {
    pub form: Forms,
}

impl DrawnEmojis {
    pub const NAME: &'static str = "drawn_emojis";

    pub fn tool(&self) -> &str {
        field_text(&self.form, TOOL)
    }

    /// What the bot reads for each.
    pub fn bodies(&self) -> Vec<Value> {
        let kind = field_text(&self.form, KIND);
        let names = ids_sent(&self.form, CALLED).into_iter();
        names
            .zip(ids_sent(&self.form, IMAGE))
            .map(|(name, image)| json!({ "name": name, "mimeType": kind, "data": image }))
            .collect()
    }
}

impl FormAccess for DrawnEmojis {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        sent_fields(form, &[TOOL, CALLED, KIND, IMAGE]);
        form.field_required(CALLED, true);
        form.field_required(IMAGE, true);
    }
}

impl RuniqueForm for DrawnEmojis {}

/// The icon of a role.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RoleIcon {
    pub form: Forms,
}

impl RoleIcon {
    pub const NAME: &'static str = "role_icon";

    /// What the bot reads.
    pub fn body(&self) -> Value {
        json!({
            "roleId": field_text(&self.form, ROLE),
            "mimeType": field_text(&self.form, KIND),
            "data": field_text(&self.form, IMAGE),
        })
    }
}

impl FormAccess for RoleIcon {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        sent_fields(form, &[ROLE, KIND, IMAGE]);
    }
}

impl RuniqueForm for RoleIcon {}

/// A sticker, with the emoji that goes with it.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct DrawnSticker {
    pub form: Forms,
}

impl DrawnSticker {
    pub const NAME: &'static str = "drawn_sticker";

    /// What the bot reads.
    pub fn body(&self) -> Value {
        json!({
            "name": field_text(&self.form, CALLED),
            "tags": field_text(&self.form, TAGS),
            "data": field_text(&self.form, IMAGE),
        })
    }
}

impl FormAccess for DrawnSticker {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        sent_fields(form, &[CALLED, TAGS, IMAGE]);
    }
}

impl RuniqueForm for DrawnSticker {}
