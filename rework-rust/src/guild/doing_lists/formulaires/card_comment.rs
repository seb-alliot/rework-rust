//! `POST` and `PATCH …/doing-lists/{list_id}/items/{item_id}/comments`: what a
//! member writes under a card (`guild::doing_lists::card_thread`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::web::sent_values::cut_text;
use entities_team::doing_list_event;
use form_shared::{leave_labels_to_page, settings_parts::field_text};

const LONGEST_COMMENT: usize = 4000;

#[form(schema = doing_list_event, fields = [body])]
pub struct CardComment;

impl CardComment {
    pub const NAME: &'static str = "event";

    /// What the route reads.
    pub fn body(&self) -> Value {
        json!({ "body": field_text(&self.form, "body") })
    }
}

#[async_trait]
impl RuniqueForm for CardComment {
    fn customize(form: &mut Forms) {
        // Two rows are the browser's own; the page's sheet sets the height.
        let mut body = TextField::plaintext("body").rows(2);
        body.set_required(true, Some(&t("api.list_comment_empty")));
        form.field(&body);
        let ask = t("dashboard.dl_comment_ph");
        form.field_placeholder("body", &ask)
            .field_attr("body", "maxlength", &LONGEST_COMMENT.to_string())
            .field_attr("body", "aria-label", &ask)
            .field_attr("body", "data-filled", "");
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "body" {
            let body = cut_text(self.form.fields()[name].value(), LONGEST_COMMENT).to_string();
            self.add_value(name, &body);
        }
        true
    }
}
