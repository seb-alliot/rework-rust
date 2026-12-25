//! `POST /dashboard/{guild_id}/tickets/macros/signature/save`: what the member signs
//! their answers with. `guild::tickets::signature` saves it, and holds its own route to
//! the same rule. Empty for no signature: the row may only say who the answers are from.
use runique::prelude::*;

use base::common::web::sent_values::cut_text;
use entities_support::ticket_staff_signature;
use form_shared::{
    leave_labels_to_page,
    sent_columns::as_typed,
    sent_in_camel_case,
    settings_parts::{field_text, toggle},
};

const LONGEST: usize = 1000;

const CONTENT: &str = "content";
const SENT_AS_ME: &str = "send_as_me";

#[form(schema = ticket_staff_signature, fields = [content, send_as_me])]
pub struct Signature;

impl Signature {
    pub const NAME: &'static str = "signature";

    /// What is kept of the signature `sent`.
    pub fn kept(sent: &str) -> &str {
        cut_text(sent, LONGEST)
    }

    pub fn content(&self) -> &str {
        Self::kept(field_text(self.forms(), CONTENT))
    }

    /// Whether the bot posts the answers under the name of the member.
    pub fn is_sent_as_me(&self) -> bool {
        self.cleaned(SENT_AS_ME).unwrap_or_default()
    }
}

impl RuniqueForm for Signature {
    fn customize(form: &mut Forms) {
        as_typed(form, &[CONTENT]);
        toggle(form, SENT_AS_ME);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
