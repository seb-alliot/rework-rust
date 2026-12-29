//! The games of the page, and the channel each is played in.
use runique::prelude::*;

use super::{
    bot_answers::{Progress, Settings},
    game_list::{GAMES, Game},
};
use named_members::Identity;
use tools::{
    discord::discord_text::{Piece, pieces},
    forms::form_choices::Choice,
    writing::translated_texts::{number, text},
};

/// What runs on Discord: what is saved, whatever is being changed.
#[derive(Serialize)]
pub(super) struct Status {
    games: Vec<Place>,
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
    /// The story its members write, empty for the other games.
    story: String,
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
        let said = |label: &str, value: String| Fact {
            label: format!("{}{}", text(label), text("common_colon")),
            value,
        };
        let player = |label: &str, id: &Option<String>| {
            let name = id.as_ref().map_or_else(
                || text("fun_none"),
                |id| {
                    names
                        .get(id)
                        .map_or(id, |known| &known.display_name)
                        .clone()
                },
            );
            said(label, name)
        };
        let (mut secret, mut clue) = (None, Vec::new());
        let mut story = String::new();
        let facts = match self.key {
            "counting" => vec![
                said("fun_stat_counting", number(progress.counting_current)),
                player("fun_last_player", &progress.counting_last_user_id),
            ],
            "guess" => {
                let target = progress.guess_number_target;
                secret = Some(if target > 0 {
                    target.to_string()
                } else {
                    String::new()
                });
                vec![said("fun_guess_target", String::new())]
            }
            "wordchain" => {
                let last = progress.word_chain_last_word.clone();
                vec![
                    said(
                        "fun_wordchain_last_word",
                        last.unwrap_or_else(|| text("fun_none")),
                    ),
                    said(
                        "fun_wordchain_length",
                        progress.word_chain_length.to_string(),
                    ),
                    said(
                        "fun_wordchain_record",
                        progress.word_chain_record.to_string(),
                    ),
                    player("fun_last_player", &progress.word_chain_last_user_id),
                ]
            }
            "emojiriddle" => {
                clue = pieces(progress.emoji_riddle_emojis.as_deref().unwrap_or("❓"));
                vec![said("fun_emojiriddle_current_clue", String::new())]
            }
            "oneword" => {
                story.clone_from(&progress.one_word_story_text);
                vec![player(
                    "fun_last_author",
                    &progress.one_word_story_last_user_id,
                )]
            }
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
            story,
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
