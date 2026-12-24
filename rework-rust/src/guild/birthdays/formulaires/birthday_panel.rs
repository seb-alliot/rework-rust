//! `POST /dashboard/{guild_id}/birthdays/members/panel`: the message under which the
//! members write their date. The bot posts it: no row holds it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{field_text, id_sent};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BirthdayPanel {
    pub form: Forms,
}

impl BirthdayPanel {
    pub const NAME: &'static str = "birthday_panel";

    pub fn body(&self) -> Value {
        json!({
            "channelId": id_sent(&self.form, "channelId"),
            "text": field_text(&self.form, "text"),
        })
    }
}

impl FormAccess for BirthdayPanel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["channelId", "text"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for BirthdayPanel {}
