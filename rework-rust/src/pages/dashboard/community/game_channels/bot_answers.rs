//! What the bot answers about the games.
use runique::prelude::*;

/// `/fun`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) config: Settings,
    pub(super) game_state: Progress,
    /// The games won that bring a reward, for each member.
    pub(super) rewards_per_day: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub(super) fun_counting_channel_id: Option<String>,
    pub(super) fun_one_word_story_channel_id: Option<String>,
    pub(super) fun_guess_number_channel_id: Option<String>,
    pub(super) fun_word_chain_channel_id: Option<String>,
    pub(super) fun_emoji_riddle_channel_id: Option<String>,
    pub(super) fun_never_say_channel_id: Option<String>,
    pub(super) fun_emoji_only_channel_id: Option<String>,
    pub(super) fun_image_of_day_channel_id: Option<String>,
    pub(super) fun_punitive_mode: Option<bool>,
    pub(super) fun_reward_coins: i64,
    pub(super) fun_reward_xp: i64,
    pub(super) fun_emoji_riddle_use_defaults: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Progress {
    pub(super) counting_current: i64,
    pub(super) counting_last_user_id: Option<String>,
    pub(super) one_word_story_last_user_id: Option<String>,
    pub(super) one_word_story_text: String,
    pub(super) guess_number_target: i64,
    pub(super) word_chain_last_word: Option<String>,
    pub(super) word_chain_last_user_id: Option<String>,
    pub(super) word_chain_length: i64,
    pub(super) word_chain_record: i64,
    pub(super) emoji_riddle_emojis: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Riddles {
    pub(super) riddles: Vec<Riddle>,
    pub(super) defaults: Vec<GivenRiddle>,
}

#[derive(Deserialize)]
pub(super) struct Riddle {
    pub(super) id: String,
    pub(super) emojis: String,
    pub(super) answers: Vec<String>,
}

/// One of those the bot comes with.
#[derive(Deserialize)]
pub(super) struct GivenRiddle {
    pub(super) emojis: String,
    pub(super) answers: Vec<String>,
}
