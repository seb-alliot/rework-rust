//! The answers to the running question of a quiz.
pub mod results;
pub mod statistics;

use runique::prelude::*;

use super::{QUIZ_ANSWER, QUIZ_MENU, after, event_of};
use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_community_life::event_quiz_question::{Entity, EventStatus, Model};
use guild_events::{
    public_quiz::{label, options_of},
    quiz_answers::record,
};

pub async fn answer_by_button(call: &ComponentCall) -> Result<(), Failed> {
    let Some((question_id, place)) = after(&call.custom_id, QUIZ_ANSWER).split_once(':') else {
        return Ok(());
    };
    answer(call, question_id, place).await
}

pub async fn answer_by_menu(call: &ComponentCall) -> Result<(), Failed> {
    let place = call.values.first().map_or("", String::as_str);
    answer(call, after(&call.custom_id, QUIZ_MENU), place).await
}

/// `place`: of the answer among the options, from 0.
async fn answer(call: &ComponentCall, question_id: &str, place: &str) -> Result<(), Failed> {
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    let running = running_question(db, guild_id, question_id).await?;
    let chosen = running.as_ref().zip(place.parse::<usize>().ok());
    let chosen = chosen.and_then(|(question, place)| {
        let text = options_of(question).get(place).map(label)?;
        Some((question, i32::try_from(place).ok()?, text))
    });

    let emojis = Emojis::of_discord().await;
    let told = match chosen {
        Some((question, place, text)) => {
            record(db, guild_id, question, place, &member).await?;
            let told = said_with(call.lang, "quiz_msg_recorded", &[("answer", text)]);
            format!("{} {told}", emojis.draw(":success:"))
        }
        None => {
            let told = said(call.lang, "quiz_msg_closed");
            format!("{} {told}", emojis.draw(":error:"))
        }
    };
    call.edit_answer(&Message::text(told)).await
}

/// The question, while the server's quiz is at it.
async fn running_question(
    db: &ADb,
    guild_id: &str,
    question_id: &str,
) -> Result<Option<Model>, DbErr> {
    let question = search!(Entity => Id eq question_id).first(db).await?;
    let Some(question) = question.filter(|question| question.status == EventStatus::Ongoing) else {
        return Ok(None);
    };
    let event = event_of(db, guild_id, &question.event_id).await?;
    Ok(event.map(|_| question))
}
