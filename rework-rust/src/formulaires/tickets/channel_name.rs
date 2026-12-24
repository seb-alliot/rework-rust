//! `POST /api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/rename`: another
//! name for the ticket's channel (`guild::tickets::channel_name`, which makes
//! it one Discord accepts).
use runique::{prelude::*, translation::t};

/// By hand: only Discord keeps the name.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ChannelName {
    pub form: Forms,
}

impl ChannelName {
    pub const NAME: &'static str = "channel_name";
}

impl FormAccess for ChannelName {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let ask = t("dashboard.e1_tickets_rename_ph");
        let mut name = TextField::text("name").placeholder(&ask);
        name.set_required(true, Some(t("api.ticket_name_required").as_ref()));
        form.field(&name);
        form.field_attr("name", "aria-label", &ask);
    }
}

impl RuniqueForm for ChannelName {}
