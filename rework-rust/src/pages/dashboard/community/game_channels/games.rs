//! The games of the page, and the channel each is played in.
use runique::prelude::*;

use super::bot_answers::{Progress, Settings};
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    forms::form_choices::{Choice, Identity},
    writing::translated_texts::{number, text},
};

/// A game, which runs once it has a channel.
pub(super) struct Game {
    /// Its texts start with `fun_{key}`.
    pub(super) key: &'static str,
    pub(super) icon: &'static str,
    /// The field that holds its channel.
    pub(super) field: &'static str,
    pub(super) channel: fn(&Settings) -> &Option<String>,
    /// The path that starts it again.
    reset: Option<&'static str>,
    /// How serious it is to start it again.
    tone: &'static str,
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

/// What runs on Discord: what is saved, whatever is being changed.
#[derive(Serialize)]
pub(super) struct Status {
    games: Vec<Place>,
    pub(super) confessions: Place,
    punitive: String,
}

#[derive(Serialize)]
pub(super) struct Place {
    title: String,
    pub(super) channel: String,
    is_on: bool,
}

#[derive(Serialize)]
pub(super) struct Overview {
    running: String,
    counting: String,
    punitive: String,
    games: Vec<Running>,
}

#[derive(Serialize)]
struct Running {
    key: &'static str,
    icon: &'static str,
    title: String,
    channel: String,
    facts: Vec<Fact>,
    /// Shown on demand, so that a screenshot doesn't give it away. Empty when there is
    /// none yet.
    secret: Option<String>,
    clue: Vec<Piece>,
    reset: Option<Reset>,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
}

#[derive(Serialize)]
struct Reset {
    path: &'static str,
    label: String,
    question: String,
    confirms: String,
    tone: &'static str,
}

/// The name of the channel `id`, or that it is gone.
pub(super) fn channel_of(id: &str, channels: &[Choice]) -> String {
    channels
        .iter()
        .find(|channel| channel.id == id)
        .map_or_else(|| text("fun_channel_gone"), |channel| channel.name.clone())
}

fn punitive(saved: &Settings) -> String {
    text(if saved.fun_punitive_mode.unwrap_or(true) {
        "fun_status_on"
    } else {
        "fun_status_off"
    })
}

impl Status {
    pub(super) fn of(saved: &Settings, channels: &[Choice]) -> Self {
        let place = |title: String, id: &Option<String>| Place {
            title,
            channel: id.as_deref().map_or_else(
                || text("fun_status_inactive"),
                |id| channel_of(id, channels),
            ),
            is_on: id.is_some(),
        };
        Self {
            games: GAMES
                .iter()
                .map(|game| place(game.title(), (game.channel)(saved)))
                .collect(),
            confessions: place(
                text("fun_confession_title"),
                &saved.fun_confession_channel_id,
            ),
            punitive: punitive(saved),
        }
    }
}

impl Overview {
    pub(super) fn of(
        saved: &Settings,
        progress: &Progress,
        channels: &[Choice],
        names: &HashMap<String, Identity>,
    ) -> Self {
        let games: Vec<_> = GAMES
            .iter()
            .filter_map(|game| {
                let channel = (game.channel)(saved).as_deref()?;
                Some(game.running(channel, progress, channels, names))
            })
            .collect();
        Self {
            running: format!("{} / {}", games.len(), GAMES.len()),
            counting: match saved.fun_counting_channel_id {
                Some(_) => number(progress.counting_current),
                None => "-".to_string(),
            },
            punitive: punitive(saved),
            games,
        }
    }
}

impl Game {
    pub(super) fn title(&self) -> String {
        text(&format!("fun_{}_title", self.key))
    }

    pub(super) fn subtitle(&self) -> String {
        text(&format!("fun_{}_subtitle", self.key))
    }

    /// What its window says: what is written there, or that the bot follows the game.
    pub(super) fn rule(&self) -> String {
        match self.reset {
            Some(_) => text("fun_game_score_rule"),
            None => text(&format!("fun_{}_hint", self.key)),
        }
    }

    fn running(
        &self,
        channel: &str,
        progress: &Progress,
        channels: &[Choice],
        names: &HashMap<String, Identity>,
    ) -> Running {
        let said = |label: &str, value: &str| Fact {
            label: format!("{} :", text(label)),
            value: value.to_string(),
        };
        let player = |label: &str, id: &Option<String>| {
            let name = id.as_ref().map_or_else(
                || text("fun_none"),
                |id| {
                    names
                        .get(id)
                        .map_or_else(|| id.clone(), |known| known.display_name.clone())
                },
            );
            said(label, &name)
        };
        let (mut secret, mut clue) = (None, Vec::new());
        let facts = match self.key {
            "counting" => vec![
                said("fun_stat_counting", &number(progress.counting_current)),
                player("fun_last_player", &progress.counting_last_user_id),
            ],
            "guess" => {
                let target = progress.guess_number_target;
                secret = Some(if target > 0 {
                    target.to_string()
                } else {
                    String::new()
                });
                vec![said("fun_guess_target", "")]
            }
            "wordchain" => {
                let last = progress.word_chain_last_word.clone();
                vec![
                    said(
                        "fun_wordchain_last_word",
                        &last.unwrap_or_else(|| text("fun_none")),
                    ),
                    player("fun_last_player", &progress.word_chain_last_user_id),
                ]
            }
            "emojiriddle" => {
                clue = pieces(progress.emoji_riddle_emojis.as_deref().unwrap_or("❓"));
                vec![said("fun_emojiriddle_current_clue", "")]
            }
            "oneword" => vec![player(
                "fun_last_author",
                &progress.one_word_story_last_user_id,
            )],
            _ => vec![Fact {
                label: self.subtitle(),
                value: String::new(),
            }],
        };
        Running {
            key: self.key,
            icon: self.icon,
            title: self.title(),
            channel: channel_of(channel, channels),
            facts,
            secret,
            clue,
            reset: self.reset.map(|path| Reset {
                path,
                label: text(&format!("fun_reset_{}_btn", self.key)),
                question: text(&format!("fun_reset_{}_confirm_title", self.key)),
                confirms: text(&format!("fun_reset_{}_confirm_btn", self.key)),
                tone: self.tone,
            }),
        }
    }
}
