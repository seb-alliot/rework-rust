//! `POST /dashboard/{guild_id}/billing/transfer`: the server the subscription goes
//! to.
use runique::prelude::*;

use base::common::writing::format::discord_id_in;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SubscriptionTransfer {
    pub form: Forms,
}

impl SubscriptionTransfer {
    pub const NAME: &'static str = "subscription_transfer";

    pub fn target(&self) -> Option<String> {
        discord_id_in(&self.cleaned::<String>("target")?)
    }
}

impl FormAccess for SubscriptionTransfer {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // The page draws the list: the bot knows the servers it may go to.
        form.field(&HiddenField::new("target"));
        form.field_required("target", true);
    }
}

impl RuniqueForm for SubscriptionTransfer {}
