//! The currency, what it is earned with, its limits, and what starts it over.
use std::mem::take;

use runique::prelude::*;

use super::{Known, answer::Config};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_economy::game_settings::{gambling, rpg_channels};
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    forms::form_choices::{Choice, SelectOption, with_missing_choices, with_missing_ids},
    writing::translated_texts::{text, text_with},
};

/// The level taken as an example of what working earns.
const EXAMPLE_LEVEL: i64 = 10;

/// The bot's own limits: `economyRewards.ts` of `@kotbo/shared`.
const LEAST_REWARD: i64 = 1;
const MOST_REWARD: i64 = 1_000_000;

const GAMES: [(&str, &str); 4] = [
    ("dice", "eco_gambling_dice"),
    ("roulette", "eco_gambling_roulette"),
    ("rps", "eco_gambling_rps"),
    ("guess", "eco_gambling_guess"),
];

const FIRST_KILLS: [(&str, &str); 3] = [
    ("NONE", "eco_first_kill_announce_none"),
    ("BOSSES", "eco_first_kill_announce_bosses"),
    ("ALL", "eco_first_kill_announce_all"),
];

/// What can be started over, as the bot names it, its icon and its texts.
const RESETS: [(&str, &str, &str, &str); 7] = [
    (
        "profiles",
        "users",
        "eco_reset_players_btn",
        "eco_reset_players_desc",
    ),
    (
        "items",
        "package",
        "eco_reset_items_btn",
        "eco_reset_items_desc",
    ),
    (
        "bestiary",
        "ghost",
        "eco_reset_bestiary_btn",
        "eco_reset_bestiary_desc",
    ),
    (
        "guilds",
        "shield",
        "eco_reset_guilds_btn",
        "eco_reset_guilds_desc",
    ),
    (
        "titles",
        "award",
        "eco_reset_titles_btn",
        "eco_reset_titles_desc",
    ),
    (
        "config",
        "settings",
        "eco_reset_config_btn",
        "eco_reset_config_desc",
    ),
    (
        "all",
        "alert-triangle",
        "eco_reset_all_btn",
        "eco_reset_all_desc",
    ),
];

/// `/economy/rpg-channels`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameChannels {
    pub channel_ids: Vec<String>,
    diverged: bool,
}

/// `/economy/gambling`, as the bot answers it.
#[derive(Deserialize)]
pub struct Gambling {
    pub games: HashMap<String, bool>,
}

#[derive(Serialize)]
pub struct Settings<'a> {
    /// `None` when the bot doesn't answer: they are then left as they are.
    game_channels: Option<PickedChannels<'a>>,
    games: Vec<Game>,
    are_all_games_open: bool,
    first_kills: Vec<SelectOption>,
    channels: Vec<Choice>,
    least_reward: i64,
    most_reward: i64,
    /// `{min}`, `{max}` and `{xp}` are filled in the browser.
    work_example: String,
    example_level: i64,
    pause_question: String,
    resets: Vec<Reset>,
    emojis: Option<Emojis>,
}

#[derive(Serialize)]
struct PickedChannels<'a> {
    picked: &'a [String],
    choices: Vec<Choice>,
    /// The commands don't share the same list.
    diverged: bool,
}

#[derive(Serialize)]
struct Game {
    id: &'static str,
    name: String,
    is_open: bool,
}

/// Something to erase, once its word is written.
#[derive(Serialize)]
pub struct Reset {
    id: &'static str,
    icon: &'static str,
    label: String,
    description: String,
    question: String,
    word_label: String,
    word: String,
    /// The word, in any case.
    pattern: String,
}

/// What is written to confirm, the same for every reset.
#[derive(Clone)]
struct Word {
    word: String,
    label: String,
    pattern: String,
}

impl Word {
    fn read() -> Self {
        let word = text("eco_reset_confirm_word");
        Self {
            label: text_with("eco_reset_confirm_label", &[("word", &word)]),
            pattern: in_any_case(&word),
            word,
        }
    }
}

impl Reset {
    fn of(
        (id, icon, label, description): (&'static str, &'static str, &str, &str),
        word: Word,
    ) -> Self {
        let label = text(label);
        Self {
            id,
            icon,
            question: text_with("eco_reset_modal_desc", &[("component", &label)]),
            label,
            description: text(description),
            word_label: word.label,
            pattern: word.pattern,
            word: word.word,
        }
    }

    fn all() -> Vec<Self> {
        let word = Word::read();
        let resets = RESETS.into_iter();
        resets.map(|reset| Self::of(reset, word.clone())).collect()
    }

    pub fn of_players() -> Self {
        Self::of(RESETS[0], Word::read())
    }
}

/// A `pattern` that takes `word` in any case, with spaces around it.
fn in_any_case(word: &str) -> String {
    let letters: String = word
        .chars()
        .map(|letter| {
            if letter.is_alphabetic() {
                format!("[{}{}]", letter.to_uppercase(), letter.to_lowercase())
            } else {
                letter.to_string()
            }
        })
        .collect();
    format!(r"\s*{letters}\s*")
}

/// What this tab reads.
pub struct Read {
    game_channels: Option<GameChannels>,
    gambling: Option<Gambling>,
    channels: Vec<Choice>,
}

impl Read {
    pub async fn of(visit: &Visit) -> Self {
        let (game_channels, gambling, channels) = tokio::join!(
            read_answer(rpg_channels::read(visit.engine(), visit.member.clone())),
            read_answer(gambling::read(visit.engine(), visit.member.clone())),
            server_choices::writable_channels(visit),
        );
        Self {
            game_channels,
            gambling,
            channels: channels.unwrap_or_default(),
        }
    }
}

impl<'a> Settings<'a> {
    pub fn of(known: &Known<'a>, read: &'a mut Read) -> Self {
        let config = known.config;
        let channels = take(&mut read.channels);
        let games = read
            .gambling
            .as_ref()
            .map_or_else(Vec::new, Gambling::shown);
        Self {
            game_channels: read.game_channels.as_ref().map(|answer| PickedChannels {
                choices: with_missing_ids(
                    channels.clone(),
                    answer.channel_ids.iter().map(String::as_str),
                    "#",
                ),
                picked: &answer.channel_ids,
                diverged: answer.diverged,
            }),
            are_all_games_open: games.iter().all(|game| game.is_open),
            games,
            first_kills: FIRST_KILLS
                .into_iter()
                .map(|(value, name)| {
                    SelectOption::of(value, name, value == config.first_kill_announce)
                })
                .collect(),
            channels: with_missing_choices(channels, &[&config.first_kill_channel_id], "#"),
            least_reward: LEAST_REWARD,
            most_reward: MOST_REWARD,
            work_example: work_example(config),
            example_level: EXAMPLE_LEVEL,
            pause_question: format!(
                "{}\n\n{}",
                text("eco_pause_confirm_title"),
                text("eco_pause_confirm_desc")
            ),
            resets: Reset::all(),
            emojis: super::emojis(known),
        }
    }
}

impl Gambling {
    fn shown(&self) -> Vec<Game> {
        GAMES
            .into_iter()
            .map(|(id, name)| Game {
                id,
                name: text(name),
                is_open: self.games.get(id).copied().unwrap_or(true),
            })
            .collect()
    }
}

fn work_example(config: &Config) -> String {
    // The name last: it is the member's own text.
    text_with(
        "eco_work_preview",
        &[
            ("level", &EXAMPLE_LEVEL.to_string()),
            ("currency", &config.currency_name),
        ],
    )
}
