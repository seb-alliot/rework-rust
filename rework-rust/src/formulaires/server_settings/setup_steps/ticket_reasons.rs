//! `POST /dashboard/{guild_id}/onboarding/tickets`: what the members write to the
//! staff for, and the colour of the panels.
use runique::prelude::*;

use form_shared::settings_parts::{field_text, ids_sent, several_ids};

const COLOUR: &str = "color";
const REASONS: &str = "reasons";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TicketReasons {
    pub form: Forms,
}

impl TicketReasons {
    pub const NAME: &'static str = "ticket_reasons";

    pub fn colour(&self) -> &str {
        field_text(&self.form, COLOUR)
    }

    /// The names of those picked, among the ones the step offers.
    pub fn picked(&self) -> Vec<String> {
        ids_sent(&self.form, REASONS)
    }
}

impl FormAccess for TicketReasons {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(COLOUR));
        several_ids(form, REASONS);
    }
}

impl RuniqueForm for TicketReasons {}
