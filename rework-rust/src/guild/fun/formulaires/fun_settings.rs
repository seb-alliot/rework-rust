//! `POST /dashboard/{guild_id}/fun/settings`: the channels and the rules of the
//! games, saved by `guild::fun::settings_changes::save`.
use runique::prelude::*;

use entities_servers::guild;
use form_shared::{leave_labels_to_page, sent_in_camel_case, settings_parts::toggle};

/// What a game won brings.
const REWARDS: [&str; 2] = ["fun_reward_coins", "fun_reward_xp"];
const PUNITIVE: &str = "fun_punitive_mode";

#[form(
    schema = guild,
    fields = [
        fun_counting_channel_id, fun_one_word_story_channel_id,
        fun_guess_number_channel_id, fun_word_chain_channel_id, fun_emoji_riddle_channel_id,
        fun_never_say_channel_id, fun_emoji_only_channel_id, fun_image_of_day_channel_id,
        fun_punitive_mode, fun_reward_coins, fun_reward_xp
    ]
)]
pub struct FunSettings;

impl FunSettings {
    /// The server is the one of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";
    /// In coins or in XP, for a game won.
    pub const MOST_REWARD: i32 = 100_000;

    /// Whether the number to guess has a channel.
    pub fn has_number_to_guess(&self) -> bool {
        self.cleaned::<String>("fun_guess_number_channel_id")
            .is_some()
    }
}

#[async_trait]
impl RuniqueForm for FunSettings {
    fn customize(form: &mut Forms) {
        toggle(form, PUNITIVE);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for reward in REWARDS {
            form.field_required(reward, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if REWARDS.contains(&name) {
            // Left empty, there is none.
            let reward = self.cleaned::<i32>(name).unwrap_or_default();
            self.add_value(name, &reward.clamp(0, Self::MOST_REWARD).to_string());
        }
        true
    }
}
