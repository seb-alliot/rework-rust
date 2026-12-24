//! `POST /dashboard/{guild_id}/fun/settings`: the channels and the rules of the
//! games, saved by `guild::fun::settings_changes::save`.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case, settings_parts::toggle},
};

const WAIT: &str = "fun_confession_cooldown_seconds";
const PUNITIVE: &str = "fun_punitive_mode";

#[form(
    schema = guild,
    fields = [
        fun_confession_cooldown_seconds, fun_counting_channel_id, fun_one_word_story_channel_id,
        fun_guess_number_channel_id, fun_word_chain_channel_id, fun_emoji_riddle_channel_id,
        fun_never_say_channel_id, fun_emoji_only_channel_id, fun_image_of_day_channel_id,
        fun_confession_channel_id, fun_confession_log_channel_id, fun_punitive_mode
    ]
)]
pub struct FunSettings;

impl FunSettings {
    /// The server is the one of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
    /// Between two confessions of a member, in seconds: a day.
    pub const LONGEST_WAIT: i32 = 86_400;

    /// The channel of the emoji riddles, `None` for none.
    pub fn riddles_in(&self) -> Option<String> {
        self.cleaned("fun_emoji_riddle_channel_id")
    }

    /// Whether the number to guess has a channel.
    pub fn has_number_to_guess(&self) -> bool {
        self.cleaned::<String>("fun_guess_number_channel_id")
            .is_some()
    }

    /// What the bot is sent, when it is the one that saves.
    pub fn for_bot(&self) -> Value {
        let columns = Self::fields().unwrap_or_default().iter();
        let sent: Map<String, Value> = columns
            .filter_map(|column| {
                let name = self.forms().fields().get(*column)?.name().to_string();
                let value = match *column {
                    WAIT => json!(self.cleaned::<i32>(column)),
                    PUNITIVE => json!(self.cleaned::<bool>(column).unwrap_or_default()),
                    _ => json!(self.cleaned::<String>(column)),
                };
                Some((name, value))
            })
            .collect();
        Value::Object(sent)
    }
}

#[async_trait]
impl RuniqueForm for FunSettings {
    fn customize(form: &mut Forms) {
        toggle(form, PUNITIVE);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field_required(WAIT, false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == WAIT {
            // Left empty, there is no wait.
            let seconds = self.cleaned::<i32>(name).unwrap_or_default();
            self.add_value(name, &seconds.clamp(0, Self::LONGEST_WAIT).to_string());
        }
        true
    }
}
