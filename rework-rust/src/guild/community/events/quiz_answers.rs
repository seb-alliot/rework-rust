//! `POST /api/public/guilds/{guild_id}/quizzes/{event_id}/answer`: a member
//! answers the running question from the page of the quiz. A new answer
//! replaces theirs.
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    sea_orm::TransactionTrait,
};

use super::{
    players::{Servers, sign_up},
    public_quiz::{ONGOING, QuizInPath, options_of, running_quiz},
};
use base_auth::signed_in::SignedIn;
use base_database::db::{create_or_change, now};
use base_discord::server_content::server::{self, Member};
use base_web::{
    request::{JsonBody, VisitorIp},
    response::Failure,
};
use entities_community_life::{
    event_participant as participant, event_quiz_question as question,
    event_quiz_response as response,
};

pub async fn answer(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(QuizInPath { guild_id, event_id }): Path<QuizInPath>,
    signed_in: Result<SignedIn, Response>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let refused = |status, key| Failure::because(status, key);
    running_quiz(db, &visitor, &guild_id, &event_id).await?;
    let Ok(SignedIn(session)) = signed_in else {
        let key = "api.quiz_sign_in";
        return Err(refused(StatusCode::UNAUTHORIZED, key));
    };

    let question_id = sent["questionId"].as_str().unwrap_or_default();
    let question = search!(question::Entity => Id eq question_id, EventId eq event_id.as_str())
        .first(db)
        .await?
        .filter(|question| question.status.db_value() == ONGOING)
        .ok_or_else(|| refused(StatusCode::CONFLICT, "api.quiz_question_over"))?;
    let chosen = sent["optionIndex"].as_i64();
    let chosen = chosen
        .and_then(|at| usize::try_from(at).ok())
        .filter(|at| *at < options_of(&question).len())
        .and_then(|at| i32::try_from(at).ok())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.quiz_answer_invalid"))?;

    let member = server::member(&guild_id, &session.user_id).await?;
    let member = (*member)
        .as_ref()
        .ok_or_else(|| refused(StatusCode::FORBIDDEN, "api.quiz_members_only"))?;
    record(db, &guild_id, &question, chosen, member).await?;
    Ok(Json(json!({ "ok": true, "optionIndex": chosen })).into_response())
}

/// Writes the answer of the member, and counts their score again.
pub async fn record(
    db: &ADb,
    guild_id: &str,
    question: &question::Model,
    chosen: i32,
    member: &Member,
) -> Result<(), DbErr> {
    let servers = Servers::of(db, guild_id).await;
    let transaction = db.begin().await?;
    let player = sign_up(&transaction, &servers, &question.event_id, member).await?;
    let player = player.id;
    let took = question.start_time.map(|start| {
        let took = (now() - start).num_milliseconds();
        i32::try_from(took).unwrap_or(i32::MAX)
    });
    let row = response::ActiveModel {
        question_id: Set(question.id.clone()),
        participant_id: Set(player.clone()),
        option_index: Set(chosen),
        is_correct: Set(chosen == question.correct_option_index),
        response_time_ms: Set(took),
        ..Default::default()
    };
    let key = [
        response::Column::QuestionId,
        response::Column::ParticipantId,
    ];
    create_or_change(&transaction, row, &key).await?;

    let right = search!(response::Entity => ParticipantId eq player.as_str(), IsCorrect eq true)
        .into_select()
        .count(&transaction)
        .await?;
    let score = participant::ActiveModel {
        id: Set(player),
        score: Set(i32::try_from(right).unwrap_or(i32::MAX)),
        ..Default::default()
    };
    score.update(&transaction).await?;
    transaction.commit().await
}
