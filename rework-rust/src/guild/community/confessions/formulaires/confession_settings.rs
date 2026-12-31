//! `POST /dashboard/{guild_id}/confessions/settings`: where the members confide and
//! what the staff sees of it, saved by `guild_confessions::settings_changes::save`.
use runique::prelude::*;

use crate::settings::Settings;
use entities_servers::guild;
use form_shared::{leave_labels_to_page, sent_in_camel_case, settings_parts::toggle};

const CHANNEL: &str = "fun_confession_channel_id";
const LOG: &str = "fun_confession_log_channel_id";
const WAIT: &str = "fun_confession_cooldown_seconds";
const REPLY_WAIT: &str = "confession_reply_cooldown_seconds";
const SHOW_AUTHOR: &str = "confession_show_author";
const REVIEW: &str = "confession_review_enabled";

#[form(
    schema = guild,
    fields = [
        fun_confession_channel_id, fun_confession_log_channel_id,
        fun_confession_cooldown_seconds, confession_reply_cooldown_seconds,
        confession_show_author, confession_review_enabled
    ]
)]
pub struct ConfessionSettings;

impl ConfessionSettings {
    /// The server is the one of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
    /// Between two messages of a member, in seconds: a day.
    pub const LONGEST_WAIT: i32 = 86_400;

    /// What was sent, once accepted.
    pub fn settings(&self) -> Settings {
        let is_on = |name: &str| self.cleaned::<bool>(name).unwrap_or_default();
        let seconds = |name: &str| self.cleaned::<i32>(name).unwrap_or_default();
        Settings {
            channel_id: self.cleaned(CHANNEL),
            log_channel_id: self.cleaned(LOG),
            cooldown_seconds: seconds(WAIT),
            reply_cooldown_seconds: seconds(REPLY_WAIT),
            show_author: is_on(SHOW_AUTHOR),
            review_enabled: is_on(REVIEW),
        }
    }
}

#[async_trait]
impl RuniqueForm for ConfessionSettings {
    fn customize(form: &mut Forms) {
        toggle(form, SHOW_AUTHOR);
        toggle(form, REVIEW);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for wait in [WAIT, REPLY_WAIT] {
            form.field_required(wait, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == WAIT || name == REPLY_WAIT {
            // Left empty, there is no wait.
            let seconds = self.cleaned::<i32>(name).unwrap_or_default();
            self.add_value(name, &seconds.clamp(0, Self::LONGEST_WAIT).to_string());
        }
        true
    }
}
