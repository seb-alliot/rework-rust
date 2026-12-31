//! The end of a question: its answer, what was answered, and what the right ones win.
use runique::{prelude::*, translation::Lang};

use super::{buttons, channel, quoted};
use crate::mention;
use base_discord::requests::messages::{self, Message};
use base_writing::{
    discord_text::without_format,
    sent_values::{cut_text, length},
};
use discord_shared::{checks::failures::Failed, language::said_with};
use entities_community_life::{
    daily_question::{self as question, DailyQuestionStatus},
    daily_question_response as response, daily_question_series as series,
};
use guild_core::language::spoken_on;
use guild_daily_questions::written_question::is_right;
use guild_progression::{
    clans::member_points::{Award, award},
    member_gains::{self, Gains},
};

const SHOWN_ANSWERS: usize = 10;
const SHOWN_WINNERS: usize = 20;
/// What a message takes.
const LONGEST: usize = 2000;

pub async fn reveal(
    engine: &AEngine,
    question: &question::Model,
    series: &series::Model,
) -> Result<(), Failed> {
    let db = &engine.db;
    // Revealed first: what it gives is only given once.
    let taken = question::Entity::update_many()
        .set(question::ActiveModel {
            status: Set(DailyQuestionStatus::Revealed),
            ..Default::default()
        })
        .filter(question::Column::Id.eq(question.id.as_str()))
        .filter(question::Column::Status.eq(DailyQuestionStatus::Open))
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(());
    }
    let responses = search!(response::Entity => QuestionId eq question.id.as_str(), asc CreatedAt)
        .all(db)
        .await?;
    if let Err(failure) = tell(db, question, series, &responses).await {
        tracing::warn!(%failure, question_id = %question.id, "résultat de question non publié");
    }

    let guild_id = series.guild_id.as_str();
    let accepted = question.answers.as_deref().unwrap_or_default();
    let winners = responses
        .iter()
        .filter(|one| is_right(&one.answer, accepted));
    let winners: Vec<&str> = winners.map(|one| one.user_id.as_str()).collect();
    for user_id in &winners {
        let gains = Gains {
            xp: series.reward_xp.into(),
            coins: series.reward_coins.into(),
        };
        let channel_id = Some(series.channel_id.as_str());
        member_gains::give(engine, guild_id, user_id, gains, channel_id).await;
    }
    if series.reward_clan_points > 0 {
        let awards = winners.iter().map(|user_id| Award {
            user_id: (*user_id).to_string(),
            amount: series.reward_clan_points.into(),
        });
        let awards: Vec<Award> = awards.collect();
        award(engine, guild_id, "QUESTION", &awards, None).await?;
    }
    Ok(())
}

async fn tell(
    db: &ADb,
    question: &question::Model,
    series: &series::Model,
    responses: &[response::Model],
) -> Result<(), Failed> {
    let channel_id = question.channel_id.as_deref();
    let channel_id = channel_id.unwrap_or(&series.channel_id);
    let Some(channel_id) = channel(&series.guild_id, channel_id).await? else {
        return Ok(());
    };
    if let Some(message_id) = question.message_id.as_deref() {
        // The button to answer goes, the text stays.
        let without_buttons = Message::default().with_components(Vec::new());
        messages::edit(&channel_id, message_id, &without_buttons)
            .await
            .ok();
    }
    let lang = spoken_on(db, &series.guild_id).await;
    let text = result(series, question, responses, lang);
    let message = Message::text(text).with_components(buttons(series, None, lang));
    messages::post(&channel_id, &message).await?;
    Ok(())
}

fn result(
    series: &series::Model,
    question: &question::Model,
    responses: &[response::Model],
    lang: Lang,
) -> String {
    let accepted = question.answers.as_deref().unwrap_or_default();
    let choices = question.choices.as_deref().unwrap_or_default();
    let mut parts = vec![format!(
        "📣 **{}**\n> {}",
        without_format(&series.name),
        question.prompt.replace('\n', "\n> ")
    )];
    if !accepted.is_empty() {
        let answer = accepted.join(" / ");
        parts.push(said_with(
            lang,
            "qotd_reveal_answer",
            &[("answer", &answer)],
        ));
    }
    let count = responses.len().to_string();
    parts.push(said_with(lang, "qotd_reveal_count", &[("count", &count)]));

    let lines: Vec<String> = if choices.is_empty() {
        let shown = responses.iter().take(SHOWN_ANSWERS);
        shown
            .map(|one| format!("- {} : {}", mention(&one.user_id), quoted(&one.answer)))
            .collect()
    } else {
        let count = |choice: &String| responses.iter().filter(|one| one.answer == *choice).count();
        let counted = choices.iter();
        counted
            .map(|choice| format!("- {choice} : **{}**", count(choice)))
            .collect()
    };
    if !lines.is_empty() {
        parts.push(lines.join("\n"));
    }
    // Without a right answer, everybody wins: nobody is named.
    let winners: Vec<&response::Model> = responses
        .iter()
        .filter(|one| !accepted.is_empty() && is_right(&one.answer, accepted))
        .collect();
    if !winners.is_empty() {
        let named = winners.iter().take(SHOWN_WINNERS);
        let named: Vec<String> = named.map(|one| mention(&one.user_id)).collect();
        let more = if winners.len() > SHOWN_WINNERS {
            " …"
        } else {
            ""
        };
        let count = winners.len().to_string();
        let told = said_with(lang, "qotd_reveal_winners", &[("count", &count)]);
        parts.push(format!("{told} {}{more}", named.join(" ")));
    }
    let text = parts.join("\n\n");
    if length(&text) > LONGEST {
        format!("{}…", cut_text(&text, LONGEST - 1))
    } else {
        text
    }
}
