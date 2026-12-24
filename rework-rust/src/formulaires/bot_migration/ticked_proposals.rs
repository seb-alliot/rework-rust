//! `POST /dashboard/{guild_id}/migration/apply`: what was found on the server and
//! is to be taken over.
use runique::{prelude::*, translation::t};

use crate::formulaires::shared::{once_each, refuse_saying};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TickedProposals {
    pub form: Forms,
}

const KEYS: &str = "keys";

impl TickedProposals {
    pub const NAME: &'static str = "ticked_proposals";

    pub fn keys(&self) -> Vec<String> {
        once_each(self.cleaned_enums::<String>(KEYS))
    }
}

impl FormAccess for TickedProposals {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page, a box beside each proposal.
        form.field(&HiddenField::new(KEYS));
    }
}

#[async_trait]
impl RuniqueForm for TickedProposals {
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != KEYS || !self.keys().is_empty() {
            return true;
        }
        let why = t("dashboard.common_reason_select_one").into_owned();
        refuse_saying(self.forms_mut(), name, why)
    }
}
