//! `POST /dashboard/{guild_id}/security/filters/nicknames/words/{word_id}/switch`:
//! turns a refused word on or off.
use runique::prelude::*;

use crate::{entities::banned_word, formulaires::shared::leave_labels_to_page};

#[form(schema = banned_word, fields = [enabled])]
pub struct BannedWordSwitch;

impl BannedWordSwitch {
    pub const NAME: &'static str = "word_switch";

    pub fn is_on(&self) -> bool {
        self.cleaned::<bool>("enabled").unwrap_or_default()
    }
}

impl RuniqueForm for BannedWordSwitch {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        // Turning it off is an answer too.
        form.field_required("enabled", false);
    }
}
