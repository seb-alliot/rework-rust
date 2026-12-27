//! `POST /dashboard/{guild_id}/mcp-settings/tone`: how the server talks, which the
//! assistants follow when they write on Discord.
use runique::prelude::*;

use entities_servers::guild;
use form_shared::{leave_labels_to_page, settings_parts::field_text};

const TONE: &str = "mcp_tone";

// Drawn by the page, which counts what is written.
#[form(schema = guild, fields = [mcp_tone])]
pub struct ServerTone;

impl ServerTone {
    /// The server is the one of the address, `{guild_id}`: `save` finds it there.
    pub const NAME: &'static str = "guild";
    pub const LONGEST: u32 = 1000;

    pub fn text(&self) -> &str {
        field_text(self.forms(), TONE)
    }
}

#[async_trait]
impl RuniqueForm for ServerTone {
    fn customize(form: &mut Forms) {
        form.field(&TextField::plaintext(TONE).max_length(Self::LONGEST, ""));
        leave_labels_to_page(form);
    }

    /// Kept without the blanks around it; empty, there is none.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let tone = self.text().to_string();
        self.add_value(TONE, &tone);
        Ok(())
    }
}
