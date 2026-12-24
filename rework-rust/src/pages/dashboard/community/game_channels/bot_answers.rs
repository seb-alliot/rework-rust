//! What the bot answers about the games.
use chrono_tz::Tz;
use runique::prelude::*;

use super::forms::Told;
use pages_core::dashboard::shared::writing::translated_texts::day_and_time;

/// `/fun`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) config: Settings,
    pub(super) game_state: Progress,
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
    pub(super) fun_confession_channel_id: Option<String>,
    pub(super) fun_confession_log_channel_id: Option<String>,
    pub(super) fun_confession_cooldown_seconds: Option<i64>,
    pub(super) fun_punitive_mode: Option<bool>,
    pub(super) fun_emoji_riddle_use_defaults: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Progress {
    pub(super) counting_current: i64,
    pub(super) counting_last_user_id: Option<String>,
    pub(super) one_word_story_last_user_id: Option<String>,
    pub(super) guess_number_target: i64,
    pub(super) word_chain_last_word: Option<String>,
    pub(super) word_chain_last_user_id: Option<String>,
    pub(super) emoji_riddle_emojis: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Confessions {
    pub(super) confessions: Vec<Confession>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Confession {
    number: i64,
    content: String,
    created_at: DateTime<Utc>,
    revealed_at: Option<String>,
    deleted_at: Option<String>,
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

impl Confession {
    pub(super) fn shown(self, zone: &Tz) -> Told {
        Told {
            number: self.number,
            date: day_and_time(&self.created_at, zone),
            content: self.content,
            is_revealed: self.revealed_at.is_some(),
            is_deleted: self.deleted_at.is_some(),
        }
    }
}
