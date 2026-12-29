//! The question a quiz is at, on its message.
use std::time::Duration;

use runique::prelude::{serde_json::Value, *};

use super::{RUNNING, embed, place, shortened};
use crate::{bad_request, public_quiz::options_of};
use base_discord::{
    DiscordError,
    requests::messages::{
        self, Message,
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use entities_community_life::{event, event_quiz_question as question};

const PATIENCE: Duration = Duration::from_secs(15);
/// Beyond, the answers are in a menu.
const MOST_BUTTONS: usize = 5;
const MOST_CHOICES: usize = 25;
const LONGEST_BUTTON: usize = 80;
const LONGEST_CHOICE: usize = 100;
const LONGEST_FIELD: usize = 1024;

/// An answer as it is read: a text, alone or beside its emoji.
fn label(option: &Value) -> &str {
    let text = option.as_str().or_else(|| option.get("text")?.as_str());
    text.unwrap_or_default()
}

/// The right answer of a question.
pub(crate) fn right_answer(question: &question::Model) -> &str {
    let place = usize::try_from(question.correct_option_index).ok();
    let right = place.and_then(|place| options_of(question).get(place));
    right.map_or("", label)
}

fn answers(question: &question::Model) -> Component {
    let options = options_of(question);
    if options.len() <= MOST_BUTTONS {
        let buttons = options.iter().enumerate().map(|(place, option)| {
            let name = format!("event-quiz-answer:{}:{place}", question.id);
            Button::new(
                Style::Primary,
                name,
                shortened(label(option), LONGEST_BUTTON),
            )
        });
        return Component::buttons(buttons.collect());
    }
    let choices = options.iter().take(MOST_CHOICES).enumerate();
    let choices = choices.map(|(place, option)| Choice {
        label: shortened(label(option), LONGEST_CHOICE),
        value: place.to_string(),
        ..Choice::default()
    });
    let name = format!("event-quiz-select:{}", question.id);
    let asked = Asked::one(name, "Choisissez votre réponse...");
    Component::menu(Menu::of_choices(asked, choices.collect()))
}

/// Shows `asked`, with the answer of `answered`. Nothing is saved before: when Discord
/// fails or drags, the quiz stays where it is.
pub(crate) async fn show(
    guild_id: &str,
    event: &event::Model,
    questions: &[question::Model],
    asked: &question::Model,
    answered: Option<&question::Model>,
) -> Result<(), Failure> {
    let place_of = questions.iter().position(|one| one.id == asked.id);
    let title = format!(
        "❓ Question {}/{} : {}",
        place_of.map_or(0, |place| place + 1),
        questions.len(),
        asked.text
    );
    let said = "Choisissez la bonne réponse ci-dessous !".to_string();
    let mut shown = embed(&title, Some(said), RUNNING);
    if let Some(answered) = answered {
        let right = right_answer(answered);
        let told = format!("La bonne réponse à la question précédente était : **{right}**");
        let told = shortened(&told, LONGEST_FIELD);
        shown
            .fields
            .push(("✅ Dernière réponse".to_string(), told, false));
    }
    shown.image = asked.image_url.clone().filter(|url| !url.is_empty());

    let mut components = vec![answers(asked)];
    let page = format!(
        "{}/{}/quiz/{}",
        SETTINGS.dashboard_origin, event.guild_id, event.id
    );
    // Discord refuses a button that leads to a plain http address.
    if page.starts_with("https://") {
        components.push(Component::buttons(vec![Button::link(
            page,
            "Jouer sur le web",
        )]));
    }
    let message = Message::embed(shown).with_components(components);

    let written = async {
        let channel_id = place(guild_id, event.channel_id.as_deref()).await?;
        let channel_id = channel_id.ok_or_else(|| bad_request("api.quiz_channel_gone"))?;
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
