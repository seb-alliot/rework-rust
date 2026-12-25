//! `POST /api/public/tickets/track/{token}/reply`: what the visitor answers
//! (`guild::tickets::outside_discord::answer`, which finds the ticket by its
//! link and gives the columns that say who writes on it).
use runique::{prelude::*, translation::t};

use super::web_ticket::LONGEST_MESSAGE;
use base::common::web::sent_values::cut_text;
use entities_support::ticket_web_message;
use form_shared::leave_labels_to_page;

#[form(schema = ticket_web_message, fields = [content])]
pub struct AskerReply;

impl AskerReply {
    pub const NAME: &'static str = "reply";
}

#[async_trait]
impl RuniqueForm for AskerReply {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(content) = form.field_mut("content") {
            content.set_required(true, Some(t("api.ticket_message_empty").as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "content" {
            let content = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut_text(&content, LONGEST_MESSAGE));
        }
        true
    }
}
