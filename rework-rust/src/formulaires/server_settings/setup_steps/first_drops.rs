//! `POST /dashboard/{guild_id}/onboarding/drops`: where the drops fall, and how often.
use runique::prelude::*;

use form_shared::settings_parts::field_text;

const CHANNEL: &str = "channel";
const RHYTHM: &str = "rhythm";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct FirstDrops {
    pub form: Forms,
}

impl FirstDrops {
    pub const NAME: &'static str = "first_drops";

    pub fn channel_id(&self) -> &str {
        field_text(&self.form, CHANNEL)
    }

    /// By its key: the page that offers it knows how many minutes it is.
    pub fn rhythm(&self) -> &str {
        field_text(&self.form, RHYTHM)
    }
}

impl FormAccess for FirstDrops {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [CHANNEL, RHYTHM] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for FirstDrops {}
