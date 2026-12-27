//! `POST /dashboard/{guild_id}/studio/emojis/delete`: an emoji of the server, or all
//! those of a row. The bot checks each one, and says why it refuses.
use runique::prelude::*;

use form_shared::settings_parts::{ids_sent, several_ids};

const EMOJIS: &str = "emojis";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct EmojiDeletion {
    pub form: Forms,
}

impl EmojiDeletion {
    pub const NAME: &'static str = "emoji_deletion";

    /// Only what can be an id: they go in an address.
    pub fn ids(&self) -> Vec<String> {
        let mut ids = ids_sent(&self.form, EMOJIS);
        ids.retain(|id| id.bytes().all(|byte| byte.is_ascii_digit()));
        ids
    }
}

impl FormAccess for EmojiDeletion {
    impl_form_access!();

    // Drawn by the page.
    fn register_fields(form: &mut Forms) {
        several_ids(form, EMOJIS);
    }
}

impl RuniqueForm for EmojiDeletion {}
