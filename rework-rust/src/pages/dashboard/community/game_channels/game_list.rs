//! The games there are.
use super::bot_answers::Settings;

/// A game, which runs once it has a channel.
pub(super) struct Game {
    /// Its texts start with `fun_{key}`.
    pub(super) key: &'static str,
    pub(super) icon: &'static str,
    /// The field that holds its channel.
    pub(super) field: &'static str,
    pub(super) channel: fn(&Settings) -> &Option<String>,
    /// The path that starts it again.
    pub(super) reset: Option<&'static str>,
    /// How serious it is to start it again.
    pub(super) tone: &'static str,
}

pub(super) const GAMES: [Game; 8] = [
    Game {
        key: "counting",
        icon: "binary",
        field: "funCountingChannelId",
        channel: |saved| &saved.fun_counting_channel_id,
        reset: Some("counting"),
        tone: "warning",
    },
    Game {
        key: "guess",
        icon: "gamepad-2",
        field: "funGuessNumberChannelId",
        channel: |saved| &saved.fun_guess_number_channel_id,
        reset: Some("guess-number"),
        tone: "usual",
    },
    Game {
        key: "wordchain",
        icon: "link",
        field: "funWordChainChannelId",
        channel: |saved| &saved.fun_word_chain_channel_id,
        reset: Some("word-chain"),
        tone: "warning",
    },
    Game {
        key: "emojiriddle",
        icon: "puzzle",
        field: "funEmojiRiddleChannelId",
        channel: |saved| &saved.fun_emoji_riddle_channel_id,
        reset: Some("emoji-riddle"),
        tone: "usual",
    },
    Game {
        key: "oneword",
        icon: "book-open",
        field: "funOneWordStoryChannelId",
        channel: |saved| &saved.fun_one_word_story_channel_id,
        reset: None,
        tone: "usual",
    },
    Game {
        key: "neversay",
        icon: "message-square-off",
        field: "funNeverSayChannelId",
        channel: |saved| &saved.fun_never_say_channel_id,
        reset: None,
        tone: "usual",
    },
    Game {
        key: "emojionly",
        icon: "sticker",
        field: "funEmojiOnlyChannelId",
        channel: |saved| &saved.fun_emoji_only_channel_id,
        reset: None,
        tone: "usual",
    },
    Game {
        key: "imageofday",
        icon: "image",
        field: "funImageOfDayChannelId",
        channel: |saved| &saved.fun_image_of_day_channel_id,
        reset: None,
        tone: "usual",
    },
];
