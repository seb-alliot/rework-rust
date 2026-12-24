//! `DELETE /api/dashboard/guilds/{guild_id}/economy/guilds/{id}`: dissolves a
//! guild of the RPG (`guild::economy::guild_changes`), once its name is written:
//! the page gives it as the `pattern` of the field.
use runique::prelude::*;

use crate::formulaires::shared::add_typed_word;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct GuildDissolution {
    pub form: Forms,
}

impl GuildDissolution {
    pub const NAME: &'static str = "dissolution";
}

impl FormAccess for GuildDissolution {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        add_typed_word(form);
    }
}

impl RuniqueForm for GuildDissolution {}
