//! `POST /events/{event_id}/next` and `/prev`: the question a quiz is at.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{EventInPath, bad_request, closing, event_not_found, own_event, tell_change};
use crate::on_discord::quiz_message;
use base_database::db::now;
use base_web::response::Failure;
use entities_community_life::{
    event::{self, EventStatus as Status},
    event_quiz_question::{self as question, EventStatus},
};
use guild_core::{access::InGuild, provisioning::UnderWay};

/// The quiz and its questions, held for one step at a time: Discord may drag, and a
/// second click would skip a question.
struct Quiz {
    event: event::Model,
    questions: Vec<question::Model>,
    _held: UnderWay,
}

impl Quiz {
    async fn of(engine: &AEngine, member: &InGuild, id: &str) -> Result<Self, Failure> {
        let db = &engine.db;
        // Whose event it is, before anything is said of it.
        own_event(db, member, id).await?;
        let Some(held) = UnderWay::start(&format!("quiz_step:{id}")) else {
            let why = t("api.quiz_step_under_way");
            return Err(Failure::refused(StatusCode::CONFLICT, &why));
        };
        // Read once held: what the step before it left.
        let event = search!(event::Entity => Id eq id).first(db).await?;
        let event = event.ok_or_else(event_not_found)?;
        if event.message_id.is_none() || event.channel_id.is_none() {
            return Err(bad_request("api.quiz_unpublished"));
        }
        let questions = search!(question::Entity => EventId eq id, asc SortOrder)
            .all(db)
            .await?;
        Ok(Self {
            event,
            questions,
            _held: held,
        })
    }

    fn current(&self) -> Option<&question::Model> {
        let mut questions = self.questions.iter();
        questions.find(|question| question.status == EventStatus::Ongoing)
    }
}

async fn write(
    transaction: &DatabaseTransaction,
    id: &str,
    changes: question::ActiveModel,
) -> Result<(), DbErr> {
    question::Entity::update_many()
        .set(changes)
        .filter(question::Column::Id.eq(id))
        .exec(transaction)
        .await?;
    Ok(())
}

fn ended() -> question::ActiveModel {
    question::ActiveModel {
        status: Set(EventStatus::Completed),
        end_time: Set(Some(now())),
        ..Default::default()
    }
}

/// `POST …/next`: the next question, or the end of the quiz after the last one.
pub async fn next(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let quiz = Quiz::of(&engine, &member, &event_id).await?;
    let current = quiz.current();
    let mut questions = quiz.questions.iter();
    let next = questions.find(|question| question.status == EventStatus::Draft);
    let answer = if let Some(next) = next {
        quiz_message::show(db, guild_id, &quiz.event, &quiz.questions, next, current).await?;
        let transaction = db.begin().await?;
        if let Some(current) = current {
            write(&transaction, &current.id, ended()).await?;
        }
        let asked = question::ActiveModel {
            status: Set(EventStatus::Ongoing),
            start_time: Set(Some(now())),
            ..Default::default()
        };
        write(&transaction, &next.id, asked).await?;
        event::Entity::update_many()
            .set(event::ActiveModel {
                status: Set(Status::Ongoing),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(event::Column::Id.eq(&event_id))
            .exec(&transaction)
            .await?;
        transaction.commit().await?;
        json!({ "status": "next_question_launched", "questionId": next.id })
    } else {
        if let Some(current) = current {
            let transaction = db.begin().await?;
            write(&transaction, &current.id, ended()).await?;
            transaction.commit().await?;
        }
        closing::close(&engine, guild_id, quiz.event).await?;
        json!({ "status": "completed" })
    };
    tell_change(&engine, guild_id).await;
    Ok(Json(answer).into_response())
}

/// `POST …/prev`: back to the question before, the one under way waits again.
pub async fn previous(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let quiz = Quiz::of(&engine, &member, &event_id).await?;
    let questions = &quiz.questions;
    let place = questions
        .iter()
        .rposition(|question| question.status == EventStatus::Completed);
    let place = place.ok_or_else(|| bad_request("api.quiz_no_previous"))?;
    let previous = &questions[place];
    let answered = place.checked_sub(1).map(|before| &questions[before]);
    quiz_message::show(
        &engine.db,
        guild_id,
        &quiz.event,
        questions,
        previous,
        answered,
    )
    .await?;

    let transaction = engine.db.begin().await?;
    if let Some(current) = quiz.current() {
        let waiting = question::ActiveModel {
            status: Set(EventStatus::Draft),
            start_time: Set(None),
            end_time: Set(None),
            ..Default::default()
        };
        write(&transaction, &current.id, waiting).await?;
    }
    let asked = question::ActiveModel {
        status: Set(EventStatus::Ongoing),
        end_time: Set(None),
        ..Default::default()
    };
    write(&transaction, &previous.id, asked).await?;
    transaction.commit().await?;
    tell_change(&engine, guild_id).await;
    let answer = json!({ "status": "ongoing", "questionId": previous.id });
    Ok(Json(answer).into_response())
}
