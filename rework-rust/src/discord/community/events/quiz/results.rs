//! What a member answered to the quizzes they played: the list, then each of them page by
//! page, shown to them alone.
use runique::prelude::*;
use twilight_model::channel::message::MessageFlags;

use crate::{RESULT_LIST, RESULT_MENU, RESULT_PAGE, after, event_of};
use base_database::data_server::data_server_of;
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
    menus::{Asked, Choice, Menu},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{Call, CommandCall, ComponentCall},
};
use entities_community_life::{
    event, event_participant as participant, event_quiz_question as question,
    event_quiz_response as response,
};
use guild_events::{
    on_discord::{RUNNING, embed, shortened},
    public_quiz::{label, options_of},
};

/// What a menu holds.
const MOST_LISTED: u64 = 25;
const LONGEST_LISTED: usize = 100;
const BY_PAGE: u64 = 10;
const LONGEST_QUESTION: usize = 200;
const LONGEST_ANSWER: usize = 100;

pub async fn command(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return crate::tell(call, said(call.lang, "b5_guild_only")).await;
    };
    call.answer_later_privately().await?;
    let list = list(call, guild_id).await?;
    call.edit_answer(&list).await
}

pub async fn back_to_list(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.update_later().await?;
    let list = list(call, guild_id).await?;
    call.update(list).await
}

pub async fn choose(call: &ComponentCall) -> Result<(), Failed> {
    let Some(event_id) = call.values.first() else {
        return Ok(());
    };
    show_page(call, event_id, 0).await
}

pub async fn turn_page(call: &ComponentCall) -> Result<(), Failed> {
    let Some((event_id, page)) = after(&call.custom_id, RESULT_PAGE).split_once(':') else {
        return Ok(());
    };
    show_page(call, event_id, page.parse().unwrap_or(0)).await
}

/// The events the member took part in, the latest first.
async fn list(call: &Call, guild_id: &str) -> Result<Message, DbErr> {
    let db = &call.engine.db;
    let lang = call.lang;
    let data_id = data_server_of(db, guild_id, participant::Entity).await;
    let played: Vec<(i32, event::Model)> = search!(participant::Entity =>
        UserId eq call.user_id.as_str(), GuildId eq data_id)
    .into_select()
    .find_also_related(event::Entity)
    .order_by_desc(event::Column::CreatedAt)
    .limit(MOST_LISTED)
    .all(db)
    .await?
    .into_iter()
    .filter_map(|(player, event)| Some((player.score, event?)))
    .collect();
    if played.is_empty() {
        let none = "❌ Tu n'as participé à aucun quiz pour le moment.";
        return Ok(Message::text(none).with_components(Vec::new()));
    }

    let written = if lang.code() == "fr" {
        "%d/%m/%Y"
    } else {
        "%-m/%-d/%Y"
    };
    let choices = played.into_iter().map(|(score, event)| {
        let date = event.created_at.format(written).to_string();
        let date = said_with(lang, "x2_ih_quiz_results_date", &[("date", &date)]);
        Choice {
            label: shortened(&event.title, LONGEST_LISTED),
            value: event.id,
            description: Some(format!("Score: {score} - {date}")),
            ..Choice::default()
        }
    });
    let asked = Asked::one(RESULT_MENU, said(lang, "x2_ih_quiz_results_placeholder"));
    let menu = Component::menu(Menu::of_choices(asked, choices.collect()));
    let shown = embed(
        &said(lang, "x2_ih_quiz_results_title"),
        Some(said(lang, "x2_ih_quiz_results_desc")),
        RUNNING,
    );
    Ok(Message::embed(shown).with_components(vec![menu]))
}

/// Over the message of the member, or in one of their own when the button is on a message
/// everybody sees.
async fn show_page(call: &ComponentCall, event_id: &str, page: u64) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let flags = call.message.as_ref().and_then(|message| message.flags);
    let is_theirs = flags.is_some_and(|flags| flags.contains(MessageFlags::EPHEMERAL));
    if is_theirs {
        call.update_later().await?;
    } else {
        call.answer_later_privately().await?;
    }
    let shown = match event_of(&call.engine.db, guild_id, event_id).await? {
        Some(event) => answers(call, &event, page).await?,
        None => Message::text("❌ Événement introuvable.").with_components(Vec::new()),
    };
    call.edit_answer(&shown).await
}

async fn answers(call: &Call, event: &event::Model, page: u64) -> Result<Message, DbErr> {
    let db = &call.engine.db;
    let event_id = event.id.as_str();
    let asked = || search!(question::Entity => EventId eq event_id, asc SortOrder, asc Id);
    let pages = asked().count(db).await?.div_ceil(BY_PAGE).max(1);
    let page = page.min(pages - 1);
    let first = page * BY_PAGE;
    let questions = asked().offset(first).limit(BY_PAGE).all(db).await?;
    let given = given_answers(db, &call.user_id, event_id, &questions).await?;

    let title = format!("📈 Résultats : {}", event.title);
    let said = format!(
        "Voici le détail de tes réponses (Page {}/{pages}).",
        page + 1
    );
    let mut shown = embed(&title, Some(said), RUNNING);
    for (question, number) in questions.iter().zip(first + 1..) {
        let option = |place: i32| {
            let place = usize::try_from(place).ok();
            let option = place.and_then(|place| options_of(question).get(place));
            shortened(option.map(label).unwrap_or_default(), LONGEST_ANSWER)
        };
        let answer = given.get(&question.id);
        let (icon, theirs) = match answer {
            Some(answer) => (
                if answer.is_correct { "✅" } else { "❌" },
                option(answer.option_index),
            ),
            None => ("⚪", "*Pas de réponse*".to_string()),
        };
        let right = option(question.correct_option_index);
        shown.fields.push((
            format!("{number}. {}", shortened(&question.text, LONGEST_QUESTION)),
            format!("Ta réponse : {icon} **{theirs}**\nBonne réponse : **{right}**"),
            false,
        ));
    }

    let to_page = |page: u64, label: &str| {
        let name = format!("{RESULT_PAGE}{event_id}:{page}");
        Button::new(Style::Secondary, name, label)
    };
    let mut buttons = Vec::new();
    if page > 0 {
        buttons.push(to_page(page - 1, "Précédent"));
    }
    if page + 1 < pages {
        buttons.push(to_page(page + 1, "Suivant"));
    }
    buttons.push(Button::new(Style::Danger, RESULT_LIST, "Retour à la liste"));
    Ok(Message::embed(shown).with_components(vec![Component::buttons(buttons)]))
}

/// What the member answered to `questions`, by question.
async fn given_answers(
    db: &ADb,
    user_id: &str,
    event_id: &str,
    questions: &[question::Model],
) -> Result<HashMap<Pk, response::Model>, DbErr> {
    let player = search!(participant::Entity => EventId eq event_id, UserId eq user_id)
        .first(db)
        .await?;
    let Some(player) = player else {
        return Ok(HashMap::new());
    };
    let ids: Vec<Pk> = questions.iter().map(|asked| asked.id.clone()).collect();
    let given = search!(response::Entity => ParticipantId eq player.id, QuestionId in (ids))
        .all(db)
        .await?;
    let by_question = given.into_iter();
    Ok(by_question
        .map(|answer| (answer.question_id.clone(), answer))
        .collect())
}
