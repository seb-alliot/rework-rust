//! `PATCH /api/dashboard/guilds/{guild_id}/fun`: the channels and the rules of
//! the games (`guild::fun::settings_changes::write`).
use runique::prelude::*;

use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const WAIT: &str = "fun_confession_cooldown_seconds";
/// Between two confessions of a member, in seconds: a day.
const LONGEST_WAIT: i32 = 86_400;

#[form(
    schema = guild,
    fields = [
        fun_confession_cooldown_seconds, fun_counting_channel_id, fun_one_word_story_channel_id,
        fun_guess_number_channel_id, fun_word_chain_channel_id, fun_emoji_riddle_channel_id,
        fun_never_say_channel_id, fun_emoji_only_channel_id, fun_image_of_day_channel_id,
        fun_confession_channel_id, fun_confession_log_channel_id, fun_punitive_mode,
        fun_emoji_riddle_use_defaults
    ]
)]
pub struct FunSettings;

impl FunSettings {
    /// The server is the one of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
}

#[async_trait]
impl RuniqueForm for FunSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Left empty, the wait stays as it is.
        form.field_required(WAIT, false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == WAIT
            && let Some(seconds) = self.cleaned::<i32>(name)
        {
            self.add_value(name, &seconds.clamp(0, LONGEST_WAIT).to_string());
        }
        true
    }
}
