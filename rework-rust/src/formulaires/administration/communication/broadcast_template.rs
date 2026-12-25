//! `POST /api/admin/broadcast/templates`: an announcement kept under a name
//! (`administration::communication::broadcast::templates::add`). `targetGuilds` and
//! `translations` go as JSON; the route checks the second and draws its emojis.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base::common::web::sent_values::{cut_text, length};
use entities_kotbo_admin::broadcast_template;
use form_shared::{leave_labels_to_page, refuse, sent_in_camel_case, texts_in};

const LONGEST_NAME: usize = 120;
/// What Discord allows in a message's card.
const LONGEST_MESSAGE: usize = 4000;

#[form(
    schema = broadcast_template,
    fields = [
        name, message, translations, title, color, thumbnail_url, image_url, footer_text,
        target, target_guilds, channel_pref
    ]
)]
pub struct BroadcastTemplate;

impl BroadcastTemplate {
    pub const NAME: &'static str = "broadcast_template";
}

#[async_trait]
impl RuniqueForm for BroadcastTemplate {
    fn customize(form: &mut Forms) {
        for (name, why) in [
            ("name", "api.broadcast_template_needs_name"),
            ("message", "api.broadcast_needs_message"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        for name in ["color", "target", "channel_pref"] {
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "name" => cut_text(sent, LONGEST_NAME).to_string(),
            "message" if length(sent) > LONGEST_MESSAGE => {
                return refuse(self.forms_mut(), name, "api.broadcast_message_too_long");
            }
            "target_guilds" => json!(texts_in(sent)).to_string(),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}
