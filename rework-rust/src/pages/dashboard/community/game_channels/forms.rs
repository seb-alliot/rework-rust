//! The settings of a game, the confessions and the riddles.
use runique::prelude::*;

use super::{
    Asked,
    bot_answers::{Riddles, Settings},
    games::{GAMES, channel_of},
};
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

/// The bot's own limit.
const MOST_RIDDLES: usize = 200;

#[derive(Serialize)]
pub(super) struct ConfessionsTab {
    pub(super) is_on: bool,
    pub(super) list: Vec<Told>,
}

#[derive(Serialize)]
pub(super) struct Told {
    pub(super) number: i64,
    pub(super) date: String,
    pub(super) content: String,
    pub(super) is_revealed: bool,
    pub(super) is_deleted: bool,
}

#[derive(Serialize)]
pub(super) struct RiddlesTab {
    address: String,
    count: String,
    is_full: bool,
    uses_given: bool,
    given_hint: String,
    given_title: String,
    pub(super) riddles: Vec<ShownRiddle>,
    given: Vec<ShownRiddle>,
    pub(super) form: Option<RiddleForm>,
}

#[derive(Serialize)]
pub(super) struct ShownRiddle {
    pub(super) id: String,
    is_edited: bool,
    clue: Vec<Piece>,
    answers: Vec<String>,
    edit_label: String,
    delete_label: String,
}

#[derive(Serialize)]
pub(super) struct RiddleForm {
    /// The server has as many as it can: it can't be added.
    is_refused: bool,
    /// What follows the address of the page.
    sent_to: String,
    emojis: String,
    answers: String,
    save: String,
}

#[derive(Serialize)]
pub(super) struct Form {
    games: Vec<GameField>,
    channels: Vec<Choice>,
    is_punitive: bool,
    confessions_id: String,
    log_id: String,
    cooldown: i64,
}

#[derive(Serialize)]
struct GameField {
    key: &'static str,
    field: &'static str,
    icon: &'static str,
    title: String,
    subtitle: String,
    rule: String,
    channel_id: String,
    channel: String,
}

impl RiddlesTab {
    pub(super) fn of(
        answer: Riddles,
        saved: &Settings,
        asked: &Asked,
        address: String,
        may_manage: bool,
    ) -> Self {
        let is_full = answer.riddles.len() >= MOST_RIDDLES;
        let edited = asked
            .edit
            .as_deref()
            .and_then(|edited| answer.riddles.iter().find(|riddle| riddle.id == edited));
        let writes = may_manage && (edited.is_some() || asked.new.is_some());
        let edited_id = edited.map(|riddle| riddle.id.clone());
        let given_count = answer.defaults.len().to_string();
        Self {
            address,
            count: text_with(
                "fun_riddles_count",
                &[
                    ("count", &answer.riddles.len().to_string()),
                    ("max", &MOST_RIDDLES.to_string()),
                ],
            ),
            is_full,
            uses_given: saved.fun_emoji_riddle_use_defaults.unwrap_or(true),
            given_hint: text_with("fun_riddles_use_defaults_desc", &[("count", &given_count)]),
            given_title: text_with("fun_riddles_defaults_toggle", &[("count", &given_count)]),
            form: writes.then(|| RiddleForm {
                is_refused: edited.is_none() && is_full,
                sent_to: edited.map_or_else(
                    || "/riddles/add".to_string(),
                    |riddle| format!("/riddles/{}/change", riddle.id),
                ),
                emojis: edited
                    .map(|riddle| riddle.emojis.clone())
                    .unwrap_or_default(),
                answers: edited
                    .map(|riddle| riddle.answers.join("\n"))
                    .unwrap_or_default(),
                save: text(if edited.is_some() {
                    "common_save"
                } else {
                    "fun_riddles_add_btn"
                }),
            }),
            riddles: answer
                .riddles
                .into_iter()
                .map(|riddle| {
                    let labelled = |name: &str| text_with(name, &[("emojis", &riddle.emojis)]);
                    ShownRiddle {
                        edit_label: labelled("fun_riddles_edit_aria"),
                        delete_label: labelled("fun_riddles_delete_aria"),
                        clue: pieces(&riddle.emojis),
                        is_edited: may_manage && edited_id.as_ref() == Some(&riddle.id),
                        id: riddle.id,
                        answers: riddle.answers,
                    }
                })
                .collect(),
            given: answer
                .defaults
                .into_iter()
                .map(|riddle| ShownRiddle {
                    id: String::new(),
                    is_edited: false,
                    clue: pieces(&riddle.emojis),
                    answers: riddle.answers.into_iter().take(1).collect(),
                    edit_label: String::new(),
                    delete_label: String::new(),
                })
                .collect(),
        }
    }
}

impl Form {
    pub(super) fn of(saved: Settings, channels: Vec<Choice>) -> Self {
        let mut used: Vec<_> = GAMES.iter().map(|game| (game.channel)(&saved)).collect();
        used.extend([
            &saved.fun_confession_channel_id,
            &saved.fun_confession_log_channel_id,
        ]);
        let games = GAMES
            .iter()
            .map(|game| {
                let channel = (game.channel)(&saved).as_deref();
                GameField {
                    key: game.key,
                    field: game.field,
                    icon: game.icon,
                    title: game.title(),
                    subtitle: game.subtitle(),
                    rule: game.rule(),
                    channel_id: channel.unwrap_or_default().to_string(),
                    channel: channel.map_or_else(String::new, |id| channel_of(id, &channels)),
                }
            })
            .collect();
        Self {
            games,
            channels: with_missing_choices(channels, &used, &text("fun_channel_gone")),
            is_punitive: saved.fun_punitive_mode.unwrap_or(true),
            confessions_id: saved.fun_confession_channel_id.unwrap_or_default(),
            log_id: saved.fun_confession_log_channel_id.unwrap_or_default(),
            cooldown: saved.fun_confession_cooldown_seconds.unwrap_or(60),
        }
    }
}
