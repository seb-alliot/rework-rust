//! `/daily-questions/{series_id}/questions` and `/daily-questions/items/{question_id}`: a
//! question is added to a series, one a member suggested is accepted, one is removed.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    sea_orm::{QuerySelect, QueryTrait, sea_query::SelectStatement},
    utils::aliases::ADb,
};

use super::{EVENTS, SavedRow, note, refused, series, series_changes::SeriesInPath, series_of};
use crate::{formulaires::NewQuestion, written_question::WrittenQuestion};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::strings_in,
    sent_values::{cut_text, text},
};
use entities_community_life::daily_question::{ActiveModel, Column, DailyQuestionStatus, Entity};
use form_shared::{sent_columns::checked, why_refused};
use guild_core::{access::InGuild, features::sections::Sections};

const MOST_QUEUED: u64 = 100;
/// Of its text, in the journal.
const LONGEST_NOTED: usize = 200;

const ADDED: &str = "Question du jour ajoutée";

#[derive(Deserialize)]
pub struct QuestionInPath {
    pub question_id: String,
}

fn unknown_question() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.qotd_question_not_found")
}

async fn check_has_room(db: &ADb, series_id: &str) -> Result<(), Failure> {
    let queued = DailyQuestionStatus::Queued;
    let queued = search!(Entity => SeriesId eq series_id, Status eq queued)
        .count(db)
        .await?;
    if queued >= MOST_QUEUED {
        return Err(refused(StatusCode::BAD_REQUEST, "api.qotd_queue_full"));
    }
    Ok(())
}

/// The keys of the series of the server: a question of another one isn't reached by
/// guessing its key.
fn series_of_server(guild_id: &str) -> SelectStatement {
    search!(series::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(series::Column::Id)
        .into_query()
}

/// Adds the question `sent` from the page to the series `series_id`.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    series_id: &str,
    mut sent: NewQuestion,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, member, EVENTS).await?;
    // Not fields: the member can't send them.
    sent.add_value("series_id", series_id);
    sent.add_value("author_id", &member.session.user_id);
    let form = checked(sent, request).await?;
    series_of(db, &member.guild_id, series_id).await?;
    check_has_room(db, series_id).await?;
    let prompt = form.prompt();
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    note(db, member, ADDED, cut_text(&prompt, LONGEST_NOTED)).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SeriesInPath { series_id }): Path<SeriesInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let list = |name: &str| sent.get(name).unwrap_or(&Value::Null);
    let written = WrittenQuestion::read(
        text(sent.get("prompt")),
        strings_in(list("choices")),
        strings_in(list("answers")),
    );
    let written = written.map_err(|fault| refused(StatusCode::BAD_REQUEST, fault.text()))?;
    let known = series_of(db, &member.guild_id, &series_id).await?;
    check_has_room(db, &series_id).await?;
    let saved = ActiveModel {
        series_id: Set(known.id),
        author_id: Set(member.session.user_id.clone()),
        prompt: Set(written.prompt.clone()),
        choices: Set(Some(written.choices)),
        answers: Set(Some(written.answers)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    note(db, &member, ADDED, cut_text(&written.prompt, LONGEST_NOTED)).await;
    let id = saved.id.to_string();
    Ok((StatusCode::CREATED, Json(SavedRow { id })).into_response())
}

/// Puts in the queue a question a member suggested.
pub async fn approve(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(QuestionInPath { question_id }): Path<QuestionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let approved = Entity::update_many()
        .set(ActiveModel {
            status: Set(DailyQuestionStatus::Queued),
            ..Default::default()
        })
        .filter(Column::Id.eq(&question_id))
        .filter(Column::Status.eq(DailyQuestionStatus::Pending))
        .filter(Column::SeriesId.in_subquery(series_of_server(&member.guild_id)))
        .exec(db)
        .await?;
    if approved.rows_affected == 0 {
        return Err(unknown_question());
    }
    note(db, &member, "Question proposée acceptée", &question_id).await;
    Ok(Json(SavedRow { id: question_id }).into_response())
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(QuestionInPath { question_id }): Path<QuestionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(&question_id))
        .filter(Column::SeriesId.in_subquery(series_of_server(&member.guild_id)))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(unknown_question());
    }
    note(db, &member, "Question du jour retirée", &question_id).await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
