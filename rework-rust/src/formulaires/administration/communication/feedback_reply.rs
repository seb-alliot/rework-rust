//! `POST /api/feedback/{feedback_id}/messages`: answers whoever reported
//! something. The bot's route (`feedback.ts`).
use runique::{prelude::*, translation::t};

use base::common::web::sent_values::cut_text;
use entities_kotbo_admin::feedback_message;
use form_shared::{leave_labels_to_page, refuse};

/// Past it, the route cuts without the page saying so.
const LONGEST_REPLY: usize = 2000;

#[form(schema = feedback_message, fields = [content])]
pub struct FeedbackReply;

impl FeedbackReply {
    /// Not `feedback`: `{feedback_id}` would be taken for the reply to change.
    pub const NAME: &'static str = "reply";
}

#[async_trait]
impl RuniqueForm for FeedbackReply {
    /// `communication/feedback.js` reads `message`, and tells itself when it is
    /// empty: the browser isn't asked to.
    fn customize(form: &mut Forms) {
        form.field(&TextField::textarea("content").rows(3));
        form.field_placeholder("content", &t("dashboard.cns_fb_reply_ph"))
            .field_attr("content", "data-field", "message")
            .field_attr("content", "aria-label", &t("dashboard.cns_fb_reply_label"));
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name != "content" {
            return true;
        }
        let reply = cut_text(self.form.fields()[name].value(), LONGEST_REPLY).to_string();
        if reply.is_empty() {
            return refuse(self.forms_mut(), name, "dashboard.cns_fb_reply_none");
        }
        self.add_value(name, &reply);
        true
    }
}
