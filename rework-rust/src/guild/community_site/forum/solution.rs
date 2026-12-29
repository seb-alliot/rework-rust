//! `POST /api/site/{site_id}/forum/topics/{topic_id}/accept`: who opened a
//! topic, or the staff, says which answer solved it. `{ postId: null }` takes
//! it back.
use runique::prelude::{serde_json::json, *};

use super::{topic, writing::TopicInPath};
use crate::visitors::{SentBody, Visit, a_minute};
use base_discord::requests::messages;
use base_web::response::Failure;
use base_writing::format::is_row_id;
use entities_websites::site_forum_post as post;

static ACCEPTED: LazyLock<RateLimiter> = LazyLock::new(|| a_minute(20));

pub async fn accept(
    visit: Visit,
    Path(TopicInPath { topic_id }): Path<TopicInPath>,
    SentBody(sent): SentBody,
) -> Result<Response, Failure> {
    let viewer = visit.signed_in().await?;
    visit.slow_down(&ACCEPTED, &viewer.user_id)?;
    let (topic, _) = visit.topic(&topic_id).await?;
    if topic.author_id != viewer.user_id && !viewer.is_staff {
        return Err(visit.no_right());
    }
    let answer = match sent["postId"].as_str().filter(|id| is_row_id(id)) {
        Some(id) => Some(answer_of(&visit, &topic, id).await?),
        None => None,
    };

    let mut change = topic::ActiveModel {
        id: Set(topic.id.clone()),
        accepted_post_id: Set(answer.as_ref().map(|answer| answer.id.clone())),
        ..Default::default()
    };
    if answer.is_some() {
        change.solved = Set(true);
    }
    change.update(visit.db()).await?;
    visit.tell_readers(&[&topic.id]);

    let message_id = answer.and_then(|answer| answer.message_id);
    if let (Some(thread_id), Some(message_id)) = (&topic.thread_id, message_id)
        && let Err(why) = messages::react(thread_id, &message_id, "✅").await
    {
        tracing::debug!(error = %why.error, topic = topic.id, "solution non marquée sur Discord");
    }
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The message `id` of the topic; the one that opens it isn't an answer.
async fn answer_of(visit: &Visit, topic: &topic::Model, id: &str) -> Result<post::Model, Failure> {
    let of_topic = search!(post::Entity =>
        TopicId eq topic.id.as_str(), DeletedAt isnull, asc CreatedAt)
    .into_select();
    let first = of_topic.clone().one(visit.db()).await?;
    let answer = of_topic
        .filter(post::Column::Id.eq(id))
        .one(visit.db())
        .await?
        .ok_or_else(|| visit.not_found())?;
    if first.is_some_and(|first| first.id == answer.id) {
        return Err(visit.no_right());
    }
    Ok(answer)
}
