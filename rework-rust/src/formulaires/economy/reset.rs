//! `POST /api/dashboard/guilds/{guild_id}/economy/reset`: starts a part of the
//! game over (`guild::economy::reset`), once a word is written: the page gives
//! it as the `pattern` of the field.
use runique::prelude::*;

use crate::formulaires::shared::{add_typed_word, refuse};

const PARTS: [&str; 7] = [
    "all", "profiles", "items", "config", "guilds", "titles", "bestiary",
];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct Reset {
    pub form: Forms,
}

impl Reset {
    pub const NAME: &'static str = "reset";
}

impl FormAccess for Reset {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&HiddenField::new("component"));
        add_typed_word(form);
    }
}

#[async_trait]
impl RuniqueForm for Reset {
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != "component" {
            return true;
        }
        let why = match self.cleaned::<String>(name) {
            None => "api.game_reset_missing",
            Some(part) if PARTS.contains(&part.as_str()) => return true,
            Some(_) => "api.game_reset_unknown",
        };
        refuse(self.forms_mut(), name, why)
    }
}
