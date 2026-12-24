//! `POST /dashboard/{guild_id}/custom-bot/token`: what Kotbo signs in to Discord
//! with as the server's bot. The bot tries it, then keeps it encrypted.
use runique::{prelude::*, translation::t};

use crate::formulaires::shared::refuse_saying;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BotToken {
    pub form: Forms,
}

const TOKEN: &str = "token";
/// The bot's own limit.
const LONGEST: usize = 200;

impl BotToken {
    pub const NAME: &'static str = "bot_token";

    pub fn token(&self) -> String {
        self.cleaned(TOKEN).unwrap_or_default()
    }
}

impl FormAccess for BotToken {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page, which hides what is typed: a password field of
        // Runique would be hashed.
        form.field(&HiddenField::new(TOKEN));
    }
}

#[async_trait]
impl RuniqueForm for BotToken {
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != TOKEN || (1..=LONGEST).contains(&self.token().len()) {
            return true;
        }
        let why = t("dashboard.common_reason_fill_field").into_owned();
        refuse_saying(self.forms_mut(), name, why)
    }
}
