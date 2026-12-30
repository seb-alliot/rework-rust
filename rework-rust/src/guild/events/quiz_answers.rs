//! `POST /api/public/guilds/{guild_id}/quizzes/{event_id}/answer`: a member
//! answers the running question from the page of the quiz. A new answer
//! replaces theirs.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    translation::t,
};

use super::public_quiz::{ONGOING, QuizInPath, options_of, running_quiz};
use base_auth::signed_in::SignedIn;
use base_database::{
    data_server::{data_server, data_server_of},
    db::{create_or_change, now},
};
use base_discord::server_content::server::{self, Member};
use base_discord_people::{identities::account_avatar, present_members::usual_picture};
use base_web::{
    request::{JsonBody, VisitorIp},
    response::Failure,
};
use entities_community_life::{
    event_participant as participant, event_quiz_question as question,
    event_quiz_response as response,
};
use entities_servers::member_profile as profile;

const PICTURE: u16 = 256;

pub async fn answer(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(QuizInPath { guild_id, event_id }): Path<QuizInPath>,
    signed_in: Result<SignedIn, Response>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let refused = |status, key| Failure::refused(status, &t(key));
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
async fn record(
    db: &ADb,
    guild_id: &str,
    question: &question::Model,
    chosen: i32,
    member: &Member,
) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let event_data_id = data_server_of(db, guild_id, participant::Entity).await;
    let transaction = db.begin().await?;
    let servers = (data_id.as_str(), event_data_id.as_str());
    let player = signed_up(&transaction, servers, question, member).await?;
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

/// The member among the players of the quiz, held until the score is written;
/// gives the identifier of the line. It hangs on their profile of the same server, written
/// first; the one the network shares is kept up to date too.
async fn signed_up(
    transaction: &DatabaseTransaction,
    (data_id, event_data_id): (&str, &str),
    question: &question::Model,
    member: &Member,
) -> Result<String, DbErr> {
    let user_id = member.id();
    let tag = member.user.tag();
    let picture = account_avatar(&member.user, PICTURE).unwrap_or_else(|| usual_picture(user_id));
    let known = |guild_id: &str| profile::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        user_tag: Set(Some(tag.clone())),
        username: Set(Some(member.user.username.clone())),
        display_name: Set(Some(member.shown_name().to_string())),
        avatar_url: Set(Some(picture.clone())),
        ..Default::default()
    };
    let key = [profile::Column::GuildId, profile::Column::UserId];
    create_or_change(transaction, known(data_id), &key).await?;
    if event_data_id != data_id {
        create_or_change(transaction, known(event_data_id), &key).await?;
    }
    let player = participant::ActiveModel {
        event_id: Set(question.event_id.clone()),
        user_id: Set(user_id.to_string()),
        guild_id: Set(event_data_id.to_string()),
        user_tag: Set(Some(tag)),
        username: Set(Some(member.user.username.clone())),
        ..Default::default()
    };
    let key = [participant::Column::EventId, participant::Column::UserId];
    let player = create_or_change(transaction, player, &key).await?;
    Ok(player.id)
}
