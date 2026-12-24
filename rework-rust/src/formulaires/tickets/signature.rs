//! `PUT /api/dashboard/guilds/{guild_id}/tickets/signature`: what the member
//! signs their answers with (`guild::tickets::signature::write`). Empty for no
//! signature: the row may only say who the answers are from.
use runique::prelude::*;

use crate::{
    common::sent_values::cut,
    entities::ticket_staff_signature,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_SIGNATURE: usize = 1000;

#[form(schema = ticket_staff_signature, fields = [content, send_as_me])]
pub struct Signature;

impl Signature {
    pub const NAME: &'static str = "signature";
}

#[async_trait]
impl RuniqueForm for Signature {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field_required("content", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "content" {
            let content = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut(&content, LONGEST_SIGNATURE));
        }
        true
    }
}
