//! The forms of `/dashboard/{guild_id}/fun`, under the names the routes of
//! `guild::fun` read, which hold their limits.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{
    id_sent, numbers_sent, toggle, toggles_sent, written,
};

const CHANNELS: [&str; 10] = [
    "funCountingChannelId",
    "funOneWordStoryChannelId",
    "funGuessNumberChannelId",
    "funWordChainChannelId",
    "funEmojiRiddleChannelId",
    "funNeverSayChannelId",
    "funEmojiOnlyChannelId",
    "funImageOfDayChannelId",
    "funConfessionChannelId",
    "funConfessionLogChannelId",
];
const WAIT: &str = "funConfessionCooldownSeconds";
const PUNITIVE: &str = "funPunitiveMode";

/// Where each game is played, and its rules.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct GameChannels {
    pub form: Forms,
}

/// A riddle of the server, an answer on each line.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct WrittenRiddle {
    pub form: Forms,
}

impl GameChannels {
    pub const NAME: &'static str = "game_channels";

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = toggles_sent(&self.form, &[PUNITIVE]);
        for name in CHANNELS {
            settings.insert(name.to_string(), id_sent(&self.form, name));
        }
        // Left empty, there is no wait.
        let wait = numbers_sent(&self.form, &[WAIT]).remove(WAIT);
        settings.insert(WAIT.to_string(), wait.unwrap_or(json!(0)));
        settings
    }
}

impl WrittenRiddle {
    pub const NAME: &'static str = "written_riddle";

    /// `None` when it has no emoji, or no answer.
    pub fn body(&self) -> Option<Value> {
        let emojis = written(&self.form, "emojis");
        let answers = written(&self.form, "answers").lines().map(str::trim);
        let answers: Vec<&str> = answers.filter(|answer| !answer.is_empty()).collect();
        let is_whole = !emojis.is_empty() && !answers.is_empty();
        is_whole.then(|| json!({ "emojis": emojis, "answers": answers }))
    }
}

impl FormAccess for GameChannels {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in CHANNELS {
            form.field(&TextField::plaintext(name));
        }
        form.field(&NumericField::float(WAIT));
        toggle(form, PUNITIVE);
    }
}

impl FormAccess for WrittenRiddle {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["emojis", "answers"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for GameChannels {}
impl RuniqueForm for WrittenRiddle {}
