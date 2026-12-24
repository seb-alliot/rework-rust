//! `POST /api/dashboard/guilds/{guild_id}/auto-thread/panels`: a message whose
//! buttons open threads (`guild::channels::thread_panels::add`). `buttons` goes
//! as JSON, and the route puts each one right.
use runique::{prelude::*, translation::t};

use crate::{
    common::{
        format::is_discord_id,
        sent_values::{cut, length},
    },
    entities::thread_panel,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const LONGEST_NAME: usize = 80;
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 2000;
const LONGEST_IMAGE_ADDRESS: usize = 500;
const USUAL_COLOUR: &str = "#5865f2";

#[form(
    schema = thread_panel,
    fields = [
        name, title, image_url, buttons, channel_id, enabled, description, color, log_channel_id
    ]
)]
pub struct NewThreadPanel;

impl NewThreadPanel {
    pub const NAME: &'static str = "thread_panel";
}

#[async_trait]
impl RuniqueForm for NewThreadPanel {
    fn customize(form: &mut Forms) {
        for (name, why) in [
            ("name", "api.thread_panel_name_required"),
            ("title", "api.thread_panel_title_required"),
            ("buttons", "api.thread_panel_buttons_required"),
            ("channel_id", "api.thread_panel_channel_invalid"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        form.field_required("description", false)
            .field_required("color", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "name" => cut(sent, LONGEST_NAME).to_string(),
            "title" => cut(sent, LONGEST_TITLE).to_string(),
            "description" => cut(sent, LONGEST_DESCRIPTION).to_string(),
            "image_url" if !sent.is_empty() && !is_image_address(sent) => {
                return refuse(self.forms_mut(), name, "api.thread_panel_image_url_invalid");
            }
            "color" if is_colour(sent) => sent.to_ascii_lowercase(),
            "color" => USUAL_COLOUR.to_string(),
            "log_channel_id" if !is_discord_id(sent) => String::new(),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}

/// An `https` address without a space in it.
fn is_image_address(address: &str) -> bool {
    let scheme = address.get(..8);
    scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
        && address.len() > 8
        && !address[8..].contains(char::is_whitespace)
        && length(address) <= LONGEST_IMAGE_ADDRESS
}

fn is_colour(sent: &str) -> bool {
    sent.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}
