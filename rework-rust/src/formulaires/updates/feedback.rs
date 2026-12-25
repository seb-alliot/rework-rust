//! `POST /api/dashboard/updates/{update_id}/feedback`: a member's opinion on an
//! update (`updates::leave_feedback`, which gives `broadcast_id` and `user_id`,
//! and the server the member is really on).
use std::ops::RangeInclusive;

use runique::{prelude::*, translation::t};

use base::common::web::sent_values::length;
use entities_kotbo_admin::broadcast_feedback;
use form_shared::{leave_labels_to_page, name_field_as, refuse};

/// In UTF-16 units. Out of them it is refused, never cut.
const LENGTHS: RangeInclusive<usize> = 5..=1500;
const WRONG_LENGTH: &str = "api.feedback_length";

#[form(schema = broadcast_feedback, fields = [guild_id, content])]
pub struct Feedback;

impl Feedback {
    /// Not `update`: `{update_id}` would be taken for the opinion to change.
    pub const NAME: &'static str = "feedback";

    /// The browser ends its lines with two characters: the opinion keeps one.
    pub fn content(&self) -> String {
        let content = self.cleaned::<String>("content").unwrap_or_default();
        content.replace("\r\n", "\n")
    }
}

#[async_trait]
impl RuniqueForm for Feedback {
    fn customize(form: &mut Forms) {
        form.field(&HiddenField::new("guild_id"));
        let mut content = TextField::plaintext("content").rows(3);
        content.set_required(true, Some(t(WRONG_LENGTH).as_ref()));
        form.field(&content);
        leave_labels_to_page(form);
        name_field_as(form, "guild_id", "guildId");
        // The page has it in its address.
        form.field_required("guild_id", false);
        form.field_placeholder("content", &t("dashboard.upd_feedback_placeholder"))
            .field_attr("content", "minlength", &LENGTHS.start().to_string())
            .field_attr("content", "maxlength", &LENGTHS.end().to_string())
            .field_attr("content", "aria-label", &t("dashboard.upd_feedback_title"));
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name != "content" {
            return true;
        }
        LENGTHS.contains(&length(&self.content())) || refuse(&mut self.form, name, WRONG_LENGTH)
    }
}
