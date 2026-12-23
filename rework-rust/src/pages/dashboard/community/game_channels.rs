//! `/dashboard/{guild_id}/fun`: the channels where the bot plays with the
//! members. The riddle being written is in the address (`?new=1`, `?edit={id}`).
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::fun;
use crate::guild::fun::confessions;
use crate::guild::fun::emoji_riddles;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        discord_text::{Piece, pieces},
        emojis::Emojis,
        form_choices::{self, Choice, Identity, keeping},
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, day_and_time, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/community/game_channels.html";
const PATH: &str = "/fun";
const MODULE: &str = "fun";
/// The bot's own limit.
const MOST_RIDDLES: usize = 200;

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_error_occurred",
    "common_reason_no_permission",
    "common_save",
    "fun_active_summary",
    "fun_confession_cooldown_hint",
    "fun_confession_cooldown_label",
    "fun_confession_deleted",
    "fun_confession_empty",
    "fun_confession_hint",
    "fun_confession_log_label",
    "fun_confession_off_title",
    "fun_confession_recent_title",
    "fun_confession_revealed",
    "fun_confession_subtitle",
    "fun_confession_title",
    "fun_channel_label",
    "fun_empty_action",
    "fun_empty_desc",
    "fun_empty_title",
    "fun_guess_reveal",
    "fun_no_channel",
    "fun_page_desc",
    "fun_page_title",
    "fun_punitive_desc",
    "fun_punitive_title",
    "fun_riddles_add_open",
    "fun_riddles_answers_hint",
    "fun_riddles_answers_label",
    "fun_riddles_answers_placeholder",
    "fun_riddles_desc",
    "fun_riddles_emojis_label",
    "fun_riddles_emojis_placeholder",
    "fun_riddles_empty_desc",
    "fun_riddles_empty_title",
    "fun_riddles_title",
    "fun_riddles_use_defaults_title",
    "fun_running_edit",
    "fun_running_title",
    "fun_settings_games_desc",
    "fun_settings_games_title",
    "fun_settings_rules_desc",
    "fun_settings_rules_title",
    "fun_stat_counting",
    "fun_tabs_label",
    "mp_module_off_title",
    "nav_modules",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Confessions,
    Riddles,
    Settings,
}

impl Tab {
    const ALL: [(Self, &str, &str, &str); 4] = [
        (Self::Overview, "", "fun_tab_overview", "gamepad-2"),
        (
            Self::Confessions,
            "confessions",
            "fun_tab_confessions",
            "message-circle",
        ),
        (Self::Riddles, "riddles", "fun_tab_riddles", "puzzle"),
        (Self::Settings, "settings", "fun_tab_settings", "settings"),
    ];

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        format!("{PATH}/{name}").trim_end_matches('/').to_string()
    }
}

/// A game, which runs once it has a channel.
struct Game {
    /// Its texts start with `fun_{key}`.
    key: &'static str,
    icon: &'static str,
    /// The field that holds its channel.
    field: &'static str,
    channel: fn(&Settings) -> &Option<String>,
    /// The path that starts it again.
    reset: Option<&'static str>,
    /// How serious it is to start it again.
    tone: &'static str,
}

const GAMES: [Game; 8] = [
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
        tone: "warning",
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

#[derive(Default, Deserialize)]
pub struct AskedTab {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// `/fun`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    config: Settings,
    game_state: Progress,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    fun_counting_channel_id: Option<String>,
    fun_one_word_story_channel_id: Option<String>,
    fun_guess_number_channel_id: Option<String>,
    fun_word_chain_channel_id: Option<String>,
    fun_emoji_riddle_channel_id: Option<String>,
    fun_never_say_channel_id: Option<String>,
    fun_emoji_only_channel_id: Option<String>,
    fun_image_of_day_channel_id: Option<String>,
    fun_confession_channel_id: Option<String>,
    fun_confession_log_channel_id: Option<String>,
    fun_confession_cooldown_seconds: Option<i64>,
    fun_punitive_mode: Option<bool>,
    fun_emoji_riddle_use_defaults: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    counting_current: i64,
    counting_last_user_id: Option<String>,
    one_word_story_last_user_id: Option<String>,
    guess_number_target: i64,
    word_chain_last_word: Option<String>,
    word_chain_last_user_id: Option<String>,
    emoji_riddle_emojis: Option<String>,
}

#[derive(Deserialize)]
struct Confessions {
    confessions: Vec<Confession>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Confession {
    number: i64,
    content: String,
    created_at: DateTime<Utc>,
    revealed_at: Option<String>,
    deleted_at: Option<String>,
}

#[derive(Deserialize)]
struct Riddles {
    riddles: Vec<Riddle>,
    defaults: Vec<GivenRiddle>,
}

#[derive(Deserialize)]
struct Riddle {
    id: String,
    emojis: String,
    answers: Vec<String>,
}

/// One of those the bot comes with.
#[derive(Deserialize)]
struct GivenRiddle {
    emojis: String,
    answers: Vec<String>,
}

/// What `pages/dashboard/community/game_channels.html` shows: the tab that isn't `None`.
#[derive(Serialize)]
struct FunPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    api: String,
    may_manage: bool,
    settings: String,
    is_answered: bool,
    overview: Option<Overview>,
    confessions: Option<ConfessionsTab>,
    riddles: Option<RiddlesTab>,
    form: Option<Form>,
    /// For the form of a riddle.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct Overview {
    running: String,
    counting: String,
    punitive: String,
    games: Vec<Running>,
}

#[derive(Serialize)]
struct Running {
    icon: &'static str,
    title: String,
    channel: String,
    facts: Vec<String>,
    /// Shown on demand, so that a screenshot doesn't give it away.
    secret: Option<String>,
    clue: Vec<Piece>,
    reset: Option<Reset>,
}

#[derive(Serialize)]
struct Reset {
    path: &'static str,
    label: String,
    question: String,
    confirms: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct ConfessionsTab {
    is_on: bool,
    list: Vec<Told>,
}

#[derive(Serialize)]
struct Told {
    number: i64,
    date: String,
    content: String,
    is_revealed: bool,
    is_deleted: bool,
}

#[derive(Serialize)]
struct RiddlesTab {
    address: String,
    count: String,
    is_full: bool,
    uses_given: bool,
    given_hint: String,
    given_title: String,
    riddles: Vec<ShownRiddle>,
    given: Vec<ShownRiddle>,
    form: Option<RiddleForm>,
}

#[derive(Serialize)]
struct ShownRiddle {
    id: String,
    clue: Vec<Piece>,
    answers: Vec<String>,
    edit_label: String,
    delete_label: String,
}

#[derive(Serialize)]
struct RiddleForm {
    title: String,
    writes: String,
    emojis: String,
    answers: String,
    save: String,
}

#[derive(Serialize)]
struct Form {
    games: Vec<GameField>,
    channels: Vec<Choice>,
    is_punitive: bool,
    confessions_id: String,
    log_id: String,
    cooldown: i64,
}

#[derive(Serialize)]
struct GameField {
    field: &'static str,
    icon: &'static str,
    title: String,
    description: String,
    channel_id: String,
}

pub async fn fun(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<AskedTab>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let tab = tab.ok().and_then(|Path(AskedTab { tab })| tab);
    let Some((tab, ..)) = Tab::ALL
        .into_iter()
        .find(|(_, name, ..)| tab.as_deref().unwrap_or_default() == *name)
    else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Query(asked) = asked.unwrap_or_default();
    let (shell, answer, zone, channels, confessions, riddles) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(fun::read(visit.engine(), visit.member.clone())),
        visit.timezone(&engine),
        form_choices::writable_channels(&visit),
        async {
            match tab {
                Tab::Confessions => {
                    read_answer::<Confessions>(confessions::read(
                        visit.engine(),
                        visit.member.clone(),
                    ))
                    .await
                }
                _ => None,
            }
        },
        async {
            match tab {
                Tab::Riddles => {
                    read_answer::<Riddles>(emoji_riddles::read(
                        visit.engine(),
                        visit.member.clone(),
                    ))
                    .await
                }
                _ => None,
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let channels = channels.unwrap_or_default();
    let id = visit.guild_id();
    let api = format!("/api/dashboard/guilds/{id}{PATH}");
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let mut page = FunPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, _, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &each.path()),
                active: each == tab,
            })
            .collect(),
        may_manage,
        settings: link_to(id, &Tab::Settings.path()),
        is_answered: match tab {
            Tab::Confessions => answer.is_some() && confessions.is_some(),
            Tab::Riddles => answer.is_some() && riddles.is_some(),
            _ => answer.is_some(),
        },
        overview: None,
        confessions: None,
        riddles: None,
        form: None,
        emojis: (tab == Tab::Riddles).then(|| Emojis::of(id)),
        text: texts(TEXTS),
        api,
    };
    if let Some(Answer { config, game_state }) = answer {
        match tab {
            Tab::Overview => {
                let players = [
                    &game_state.counting_last_user_id,
                    &game_state.word_chain_last_user_id,
                    &game_state.one_word_story_last_user_id,
                ];
                let ids: Vec<_> = players.into_iter().flatten().map(String::as_str).collect();
                let names = form_choices::members(&visit, &ids).await;
                page.overview = Some(Overview::of(&config, &game_state, &channels, &names));
            }
            Tab::Confessions => {
                page.confessions = confessions.map(|told| ConfessionsTab {
                    is_on: config.fun_confession_channel_id.is_some(),
                    list: told
                        .confessions
                        .into_iter()
                        .map(|confession| confession.shown(&zone))
                        .collect(),
                });
            }
            Tab::Riddles => {
                page.riddles = riddles.map(|riddles| {
                    let address = link_to(id, &Tab::Riddles.path());
                    RiddlesTab::of(riddles, &config, &asked, address, &page.api, may_manage)
                });
            }
            Tab::Settings => page.form = Some(Form::of(config, channels)),
        }
    }
    Ok(visit.show(TEMPLATE, &shell, MODULE, &page).await)
}

impl Overview {
    fn of(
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
            punitive: text(if saved.fun_punitive_mode.unwrap_or(true) {
                "fun_status_on"
            } else {
                "fun_status_off"
            }),
            games,
        }
    }
}

impl Game {
    fn title(&self) -> String {
        text(&format!("fun_{}_title", self.key))
    }

    fn subtitle(&self) -> String {
        text(&format!("fun_{}_subtitle", self.key))
    }

    fn running(
        &self,
        channel: &str,
        progress: &Progress,
        channels: &[Choice],
        names: &HashMap<String, Identity>,
    ) -> Running {
        let said = |label: &str, value: &str| format!("{} : {value}", text(label));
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
                secret = (progress.guess_number_target > 0)
                    .then(|| progress.guess_number_target.to_string());
                vec![text("fun_guess_target")]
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
                vec![text("fun_emojiriddle_current_clue")]
            }
            "oneword" => vec![player(
                "fun_last_author",
                &progress.one_word_story_last_user_id,
            )],
            _ => vec![self.subtitle()],
        };
        Running {
            icon: self.icon,
            title: self.title(),
            channel: form_choices::channel_name(channel, channels),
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

impl Confession {
    fn shown(self, zone: &Tz) -> Told {
        Told {
            number: self.number,
            date: day_and_time(&self.created_at, zone),
            content: self.content,
            is_revealed: self.revealed_at.is_some(),
            is_deleted: self.deleted_at.is_some(),
        }
    }
}

impl RiddlesTab {
    fn of(
        answer: Riddles,
        saved: &Settings,
        asked: &Asked,
        address: String,
        api: &str,
        may_manage: bool,
    ) -> Self {
        let is_full = answer.riddles.len() >= MOST_RIDDLES;
        let edited = asked
            .edit
            .as_deref()
            .and_then(|edited| answer.riddles.iter().find(|riddle| riddle.id == edited));
        let writes = may_manage && (edited.is_some() || asked.new.is_some() && !is_full);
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
                title: text(if edited.is_some() {
                    "fun_riddle_edit_title"
                } else {
                    "fun_riddles_add_open"
                }),
                writes: edited.map_or_else(
                    || format!("POST {api}/emoji-riddles"),
                    |riddle| format!("PATCH {api}/emoji-riddles/{}", riddle.id),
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
    fn of(saved: Settings, channels: Vec<Choice>) -> Self {
        let mut used: Vec<_> = GAMES.iter().map(|game| (game.channel)(&saved)).collect();
        used.extend([
            &saved.fun_confession_channel_id,
            &saved.fun_confession_log_channel_id,
        ]);
        Self {
            channels: keeping(channels, &used, &text("fun_channel_gone")),
            games: GAMES
                .iter()
                .map(|game| GameField {
                    field: game.field,
                    icon: game.icon,
                    title: game.title(),
                    description: match game.reset {
                        Some(_) => game.subtitle(),
                        None => text(&format!("fun_{}_hint", game.key)),
                    },
                    channel_id: (game.channel)(&saved).clone().unwrap_or_default(),
                })
                .collect(),
            is_punitive: saved.fun_punitive_mode.unwrap_or(true),
            confessions_id: saved.fun_confession_channel_id.unwrap_or_default(),
            log_id: saved.fun_confession_log_channel_id.unwrap_or_default(),
            cooldown: saved.fun_confession_cooldown_seconds.unwrap_or(60),
        }
    }
}
