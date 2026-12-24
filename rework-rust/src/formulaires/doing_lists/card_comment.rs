//! `POST` and `PATCH …/doing-lists/{list_id}/items/{item_id}/comments`: what a
//! member writes under a card (`guild::doing_lists::card_thread`).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut, entities::doing_list_event, formulaires::shared::leave_labels_to_page,
};

const LONGEST_COMMENT: usize = 4000;

#[form(schema = doing_list_event, fields = [body])]
pub struct CardComment;

impl CardComment {
    /// `save` changes the comment of the address, `{event_id}`, and creates one
    /// without it.
    pub const NAME: &'static str = "event";
}

#[async_trait]
impl RuniqueForm for CardComment {
    fn customize(form: &mut Forms) {
        // Two rows are the browser's own; the page's sheet sets the height.
        let mut body = TextField::textarea("body").rows(2);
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
            let body = cut(self.form.fields()[name].value(), LONGEST_COMMENT).to_string();
            self.add_value(name, &body);
        }
        true
    }
}
