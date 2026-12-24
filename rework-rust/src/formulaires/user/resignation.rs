//! `POST /dashboard/{guild_id}/profile/resignation/send`: why a member leaves the staff. The
//! bot keeps it and tells the managers.
use runique::prelude::*;

use crate::formulaires::shared::settings_parts::written;

const REASON: &str = "reason";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct Resignation {
    pub form: Forms,
}

impl Resignation {
    pub const NAME: &'static str = "resignation";

    /// The browser ends its lines with two characters: the reason keeps one.
    pub fn reason(&self) -> String {
        written(&self.form, REASON).replace("\r\n", "\n")
    }
}

impl FormAccess for Resignation {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(REASON));
    }
}

impl RuniqueForm for Resignation {}
