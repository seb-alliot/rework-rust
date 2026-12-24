//! `PATCH /api/dashboard/guilds/{guild_id}/banned-words/{word_id}`: turns a
//! refused word on or off (`guild::automod::banned_words::switch`).
use runique::prelude::*;

use crate::{entities::banned_word, formulaires::shared::leave_labels_to_page};

#[form(schema = banned_word, fields = [enabled])]
pub struct BannedWordSwitch;

impl BannedWordSwitch {
    /// `{word_id}` of the address names the row to change.
    pub const NAME: &'static str = "word";
}

impl RuniqueForm for BannedWordSwitch {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }
}
