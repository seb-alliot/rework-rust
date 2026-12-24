//! `PATCH /api/dashboard/guilds/{guild_id}/language`: the language the bot
//! speaks. The bot's route (`dashboard/general.ts`).
use runique::prelude::*;

use crate::{entities::guild, formulaires::shared::leave_labels_to_page};

/// Empty is that of the Discord server.
#[form(schema = guild, fields = [language])]
pub struct BotLanguage;

impl BotLanguage {
    /// `save` changes the server of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
}

#[async_trait]
impl RuniqueForm for BotLanguage {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }

    /// The bot speaks French or English: `fr-CA` is French, anything else
    /// English.
    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "language"
            && let Some(sent) = self.cleaned::<String>(name)
        {
            let is_french = sent.to_lowercase().starts_with("fr");
            self.add_value(name, if is_french { "fr" } else { "en" });
        }
        true
    }
}
