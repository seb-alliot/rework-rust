//! The message of a quiz: its announcement, the question it is at, then its results. In
//! the language of the server.
// Bot: quizMessage.ts, and `showQuizQuestion` of eventService.ts.
use std::time::Duration;

use runique::{
    prelude::{serde_json::Value, *},
    translation::Lang,
    utils::aliases::ADb,
};

use super::{OVER, RUNNING, described, place, shortened};
use crate::{bad_request, public_quiz::options_of};
use base_discord::{
    DiscordError,
    requests::messages::{
        self, Message,
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::Emojis,
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use entities_community_life::{
    event, event_participant as participant, event_quiz_question as question,
};
use guild_core::language::spoken_on;

const PATIENCE: Duration = Duration::from_secs(15);
/// Beyond, the answers are in a menu.
const MOST_BUTTONS: usize = 5;
const MOST_CHOICES: usize = 25;
const LONGEST_TITLE: usize = 200;
const LONGEST_DESCRIPTION: usize = 3000;
const LONGEST_QUESTION: usize = 1000;
const LONGEST_ANSWER: usize = 100;
const LONGEST_NAME: usize = 80;
/// The pieces of the progress bar.
const SEGMENTS: usize = 10;

/// An answer as it is read: a text, alone or beside its emoji.
fn label(option: &Value) -> &str {
    let text = option.as_str().or_else(|| option.get("text")?.as_str());
    text.unwrap_or_default()
}

/// The right answer of a question, when it is one of its options.
fn right_answer(question: &question::Model) -> Option<&str> {
    let place = usize::try_from(question.correct_option_index).ok()?;
    options_of(question).get(place).map(label)
}

/// The letter an option goes by: A for the first.
fn letter(place: usize) -> char {
    ('A'..='Z').nth(place).unwrap_or('?')
}

/// What the messages of a server are written with.
struct Words {
    lang: Lang,
    emojis: Emojis,
}

impl Words {
    async fn of(db: &ADb, guild_id: &str) -> Self {
        Self {
            lang: spoken_on(db, guild_id).await,
            emojis: Emojis::of_discord().await,
        }
    }

    fn say(&self, key: &str) -> String {
        self.lang.get(&format!("bot.quiz_msg_{key}")).into_owned()
    }

    /// An emoji of the bot, by its name.
    fn emoji(&self, name: &str) -> String {
        self.emojis.draw(&format!(":{name}:"))
    }

    fn heading(&self, title: &str) -> Component {
        let title = shortened(&self.emojis.draw(title), LONGEST_TITLE);
        Component::text(format!("### {} {title}", self.emoji("trophy")))
    }

    fn previous(&self, answer: &str) -> Component {
        let answer = shortened(answer, LONGEST_ANSWER);
        let told = self.say("previous").replace("{answer}", &answer);
        Component::text(format!("{} {told}", self.emoji("success")))
    }

    /// A small line under the rest.
    fn note(&self, emoji: &str, key: &str) -> Component {
        Component::text(format!("-# {} {}", self.emoji(emoji), self.say(key)))
    }

    /// A button to `page`. Discord refuses one that leads to a plain http address.
    fn link(&self, page: String, key: &str) -> Option<Button> {
        let is_secure = page.starts_with("https://");
        is_secure.then(|| Button::link(page, self.say(key)).with_emoji(&self.emoji("link")))
    }

    fn progress(&self, number: usize, total: usize) -> Component {
        // Rounded to the nearest piece.
        let filled = (number * SEGMENTS * 2 + total)
            .checked_div(total * 2)
            .unwrap_or(0);
        let bar: String = (0..SEGMENTS)
            .map(|piece| {
                let side = match piece {
                    0 => 'L',
                    piece if piece == SEGMENTS - 1 => 'R',
                    _ => 'M',
                };
                let state = if piece < filled { "Full" } else { "Empty" };
                self.emoji(&format!("bar{state}{side}"))
            })
            .collect();
        let told = self
            .say("progress")
            .replace("{number}", &number.to_string())
            .replace("{total}", &total.to_string());
        Component::text(format!("{bar}\n-# {told}"))
    }

    /// What the members answer with: a button for each option, or a menu.
    fn answers(&self, question: &question::Model) -> Component {
        let options = options_of(question);
        if options.len() <= MOST_BUTTONS {
            let buttons = (0..options.len()).map(|place| {
                let name = format!("event-quiz-answer:{}:{place}", question.id);
                Button::new(Style::Primary, name, letter(place))
            });
            return Component::buttons(buttons.collect());
        }
        let choices = options.iter().take(MOST_CHOICES).enumerate();
        let choices = choices.map(|(place, option)| {
            let named = format!("{}. {}", letter(place), label(option));
            Choice {
                label: shortened(&named, LONGEST_ANSWER),
                value: place.to_string(),
                ..Choice::default()
            }
        });
        let name = format!("event-quiz-select:{}", question.id);
        let asked = Asked::one(name, self.say("select"));
        Component::menu(Menu::of_choices(asked, choices.collect()))
    }
}

/// The message a quiz waits on before its first question.
pub(crate) async fn announcement(db: &ADb, guild_id: &str, event: &event::Model) -> Message {
    let words = Words::of(db, guild_id).await;
    let own = described(guild_id, event.description.as_deref()).await;
    let own = own.unwrap_or_else(|| words.say("default_description"));
    let parts = vec![
        words.heading(&event.title),
        Component::text(shortened(&words.emojis.draw(&own), LONGEST_DESCRIPTION)),
        Component::separator(true),
        words.note("clock", "waiting"),
    ];
    Message::components(vec![Component::container(Some(RUNNING), parts)])
}

fn question_message(
    words: &Words,
    event: &event::Model,
    questions: &[question::Model],
    asked: &question::Model,
    answered: Option<&question::Model>,
) -> Message {
    let place_of = questions.iter().position(|one| one.id == asked.id);
    let number = place_of.map_or(0, |place| place + 1);
    let mut parts = vec![
        words.heading(&event.title),
        words.progress(number, questions.len()),
        Component::separator(true),
    ];
    parts.extend(
        answered
            .and_then(right_answer)
            .map(|answer| words.previous(answer)),
    );
    let text = shortened(&asked.text, LONGEST_QUESTION);
    parts.push(Component::text(format!("## {text}")));
    let image = asked.image_url.clone().filter(|url| !url.is_empty());
    parts.extend(image.map(|url| Component::gallery([url])));
    let arrow = words.emoji("arrow");
    let options = options_of(asked).iter().enumerate();
    let options = options.map(|(place, option)| {
        let option = shortened(label(option), LONGEST_ANSWER);
        format!("**{}** {arrow} {option}", letter(place))
    });
    parts.push(Component::text(options.collect::<Vec<_>>().join("\n")));
    parts.push(words.answers(asked));
    parts.push(Component::separator(true));
    parts.push(words.note("info", "hint"));
    let page = format!(
        "{}/{}/quiz/{}",
        SETTINGS.dashboard_origin, event.guild_id, event.id
    );
    let link = words.link(page, "play_web");
    parts.extend(link.map(|link| Component::buttons(vec![link])));
    Message::components(vec![Component::container(Some(RUNNING), parts)])
}

/// Shows `asked`, with the answer of `answered`. Nothing is saved before: when Discord
/// fails or drags, the quiz stays where it is.
pub(crate) async fn show(
    db: &ADb,
    guild_id: &str,
    event: &event::Model,
    questions: &[question::Model],
    asked: &question::Model,
    answered: Option<&question::Model>,
) -> Result<(), Failure> {
    let written = async {
        let channel_id = place(guild_id, event.channel_id.as_deref()).await?;
        let channel_id = channel_id.ok_or_else(|| bad_request("api.quiz_channel_gone"))?;
        let words = Words::of(db, guild_id).await;
        let message = question_message(&words, event, questions, asked, answered);
        let message_id = event.message_id.as_deref().unwrap_or_default();
        match messages::edit(&channel_id, message_id, &message).await {
            Err(DiscordError::Refused(404)) => Err(bad_request("api.quiz_message_gone")),
            written => written.map_err(Failure::from),
        }
    };
    tokio::time::timeout(PATIENCE, written)
        .await
        .unwrap_or_else(|_| Err(bad_request("api.quiz_discord_silent")))
}

/// The end of a quiz: the answer to its `last` question and its first players.
pub(crate) async fn results(
    db: &ADb,
    guild_id: &str,
    event: &event::Model,
    last: Option<&question::Model>,
    first: &[participant::Model],
) -> Message {
    let words = Words::of(db, guild_id).await;
    let dot = words.emoji("dot");
    let lines = first.iter().zip(1..).map(|(player, rank): (_, usize)| {
        let rank = match rank {
            1..=3 => words.emoji(&format!("rank{rank}")),
            _ => format!("**{rank}.**"),
        };
        let tag = player.user_tag.as_deref().filter(|tag| !tag.is_empty());
        let name = shortened(tag.unwrap_or(&player.user_id), LONGEST_NAME);
        let points = words
            .say("points")
            .replace("{count}", &player.score.to_string());
        format!("{rank} {name} {dot} {points}")
    });
    let mut podium = lines.collect::<Vec<_>>().join("\n");
    if podium.is_empty() {
        podium = words.say("nobody");
    }

    let title = words.say("finished").replace("{title}", &event.title);
    let mut parts = vec![words.heading(&title)];
    let answer = last.and_then(right_answer);
    parts.extend(answer.map(|answer| words.previous(answer)));
    parts.extend([Component::separator(true), Component::text(podium)]);

    let id = &event.id;
    let stats = Button::new(
        Style::Secondary,
        format!("event-stats:{id}"),
        words.say("stats"),
    );
    let details = Button::new(
        Style::Primary,
        format!("event-result-page:{id}:0"),
        words.say("details"),
    );
    let mut buttons = vec![
        stats.with_emoji(&words.emoji("stats")),
        details.with_emoji(&words.emoji("profile")),
    ];
    let page = format!(
        "{}/dashboard/{guild_id}/events/control/{id}",
        SETTINGS.dashboard_url
    );
    buttons.extend(words.link(page, "dashboard"));
    parts.push(Component::buttons(buttons));
    Message::components(vec![Component::container(Some(OVER), parts)])
}
