//! What the members answer, in private until it is revealed, and the questions they
//! suggest.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::TryInsertResult};

use super::quoted;
use crate::{QUESTION, QUESTION_FORM, after, tell};
use base_database::db::now;
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, TextField},
    sending::calls::{Call, ComponentCall, FormCall},
};
use entities_community_life::{
    daily_question::{ActiveModel, Column, DailyQuestionStatus, Entity, Model},
    daily_question_response as response, daily_question_series as series,
};
use guild_daily_questions::{
    questions::series_of_server,
    written_question::{LONGEST_ANSWER, LONGEST_PROMPT, WrittenQuestion},
};

const LONGEST_CHOICES: u16 = 500;
/// Between two suggestions of a member.
const REST: TimeDelta = TimeDelta::days(1);

pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let mut asked = after(&call.custom_id, QUESTION).split(':');
    let (action, id) = (asked.next(), asked.next().unwrap_or_default());
    let place = asked.next().and_then(|place| place.parse::<usize>().ok());
    if action == Some("propose") {
        return call.open_form(&suggestion_form(call, id)).await;
    }

    let (db, lang) = (&call.engine.db, call.lang);
    let Some(question) = open_question(db, guild_id, id).await? else {
        return tell(call, said(lang, "qotd_closed")).await;
    };
    let choices = question.choices.as_deref().unwrap_or_default();
    if action == Some("choice") {
        let Some(choice) = place.and_then(|place| choices.get(place)) else {
            return Ok(());
        };
        let told = record(call, id, choice).await?;
        let message = Message::text(told).with_components(Vec::new());
        return call.update(message).await;
    }

    let theirs = search!(response::Entity =>
        QuestionId eq id, UserId eq call.user_id.as_str());
    if theirs.first(db).await?.is_some() {
        return tell(call, said(lang, "qotd_already")).await;
    }
    if choices.is_empty() {
        let field = TextField::line("answer").at_most(LONGEST_ANSWER as u16);
        let title = said(lang, "qotd_answer_button");
        let form = Form::new(format!("{QUESTION_FORM}free:{id}"), title)
            .with(said(lang, "qotd_field_free"), field);
        return call.open_form(&form).await;
    }
    let buttons = choices.iter().enumerate().map(|(place, choice)| {
        let name = format!("{QUESTION}choice:{id}:{place}");
        Button::new(Style::Secondary, name, choice)
    });
    let buttons = Component::buttons(buttons.collect());
    let message = Message::text(&question.prompt).with_components(vec![buttons]);
    call.answer_privately(&message).await
}

fn suggestion_form(call: &Call, series_id: &str) -> Form {
    let lang = call.lang;
    let prompt = TextField::paragraph("prompt").at_most(LONGEST_PROMPT as u16);
    let choices = TextField::paragraph("choices").at_most(LONGEST_CHOICES);
    let answer = TextField::line("answer").at_most(LONGEST_ANSWER as u16);
    let name = format!("{QUESTION_FORM}propose:{series_id}");
    Form::new(name, said(lang, "qotd_propose_title"))
        .with(said(lang, "qotd_field_prompt"), prompt)
        .with(said(lang, "qotd_field_choices"), choices.optional())
        .with(said(lang, "qotd_field_answer"), answer.optional())
}

/// The question, while it can be answered.
async fn open_question(db: &ADb, guild_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    let open = DailyQuestionStatus::Open;
    search!(Entity => Id eq id, Status eq open, RevealAt gt now())
        .filter(Column::SeriesId.in_subquery(series_of_server(guild_id)))
        .first(db)
        .await
}

/// Keeps the answer, unless the member already gave one; gives what they are told.
async fn record(call: &Call, question_id: &str, answer: &str) -> Result<String, DbErr> {
    let db = &call.engine.db;
    let new = response::ActiveModel {
        question_id: Set(question_id.to_string()),
        user_id: Set(call.user_id.clone()),
        answer: Set(answer.to_string()),
        ..Default::default()
    }
    .before_save(db, true)
    .await?;
    let kept = response::Entity::insert_many([new])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    let is_kept = matches!(kept, TryInsertResult::Inserted(count) if count > 0);
    Ok(if is_kept {
        let answer = quoted(answer);
        said_with(call.lang, "qotd_recorded", &[("answer", &answer)])
    } else {
        said(call.lang, "qotd_already")
    })
}

pub async fn take_form(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let sent = after(&call.custom_id, QUESTION_FORM);
    let Some((action, id)) = sent.split_once(':') else {
        return Ok(());
    };
    let told = if action == "free" {
        let question = open_question(&call.engine.db, guild_id, id).await?;
        let answer = call.text("answer").unwrap_or_default().trim();
        match question.filter(|_| !answer.is_empty()) {
            Some(_) => record(call, id, answer).await?,
            None => said(call.lang, "qotd_closed"),
        }
    } else {
        said(call.lang, suggest(call, guild_id, id).await?)
    };
    tell(call, told).await
}

/// Keeps the question a member suggests until the staff accepts it; gives the text that
/// says what became of it.
async fn suggest(call: &FormCall, guild_id: &str, series_id: &str) -> Result<&'static str, DbErr> {
    let db = &call.engine.db;
    let user_id = call.user_id.as_str();
    let taking = search!(series::Entity =>
        Id eq series_id, GuildId eq guild_id, AllowMemberSubmissions eq true);
    if taking.first(db).await?.is_none() {
        return Ok("qotd_propose_closed");
    }
    let recent = search!(Entity =>
        SeriesId eq series_id, AuthorId eq user_id, CreatedAt gt now() - REST);
    if recent.count(db).await? > 0 {
        return Ok("qotd_propose_limit");
    }
    let text = |name: &str| call.text(name).unwrap_or_default();
    let choices = text("choices").split('\n');
    let answers = [text("answer")].into_iter();
    let Ok(written) = WrittenQuestion::read(text("prompt"), choices, answers) else {
        return Ok("qotd_propose_invalid");
    };
    let new = ActiveModel {
        series_id: Set(series_id.to_string()),
        author_id: Set(user_id.to_string()),
        prompt: Set(written.prompt),
        choices: Set(Some(written.choices)),
        answers: Set(Some(written.answers)),
        status: Set(DailyQuestionStatus::Pending),
        ..Default::default()
    };
    new.insert(db).await?;
    Ok("qotd_propose_sent")
}
