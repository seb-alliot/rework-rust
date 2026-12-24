//! `POST /api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/close`: closes a
//! ticket. The bot's route (`modules/tickets.ts`), which doesn't read the
//! reason.
use runique::{prelude::*, translation::t};

/// By hand: the `reason` of a ticket is why it was opened.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TicketClosing {
    pub form: Forms,
}

impl TicketClosing {
    pub const NAME: &'static str = "ticket_closing";
}

impl FormAccess for TicketClosing {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let ask = t("dashboard.e1_tickets_close_reason_ph");
        // Two rows are the browser's own; the page's sheet sets the height.
        form.field(&TextField::textarea("reason").rows(2).placeholder(&ask));
        form.field_attr("reason", "class", "tk-modal__text");
    }
}

impl RuniqueForm for TicketClosing {}
