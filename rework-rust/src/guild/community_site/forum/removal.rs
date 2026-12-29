//! `DELETE /api/site/{site_id}/forum/posts/{post_id}`: an author takes their
//! message back, the staff any. The first message goes with its topic.
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::TransactionTrait;

use super::{topic, webhook, writing::touch};
use crate::visitors::Visit;
use base_database::db::now;
use base_discord::requests::webhooks;
use base_web::response::Failure;
use base_writing::format::is_row_id;
use entities_websites::site_forum_post as post;

#[derive(Deserialize)]
pub struct PostInPath {
    post_id: String,
}

pub async fn remove(
    visit: Visit,
    Path(PostInPath { post_id }): Path<PostInPath>,
) -> Result<Response, Failure> {
    let viewer = visit.signed_in().await?;
    let db = visit.db();
    if !is_row_id(&post_id) {
        return Err(visit.not_found());
    }
    let post = search!(post::Entity => Id eq post_id.as_str(), DeletedAt isnull)
        .first(db)
        .await?
        .ok_or_else(|| visit.not_found())?;
    let (topic, category) = visit.topic(&post.topic_id).await?;
    if post.author_id != viewer.user_id && !viewer.is_staff {
        return Err(visit.no_right());
    }

    let at = now();
    let transaction = db.begin().await?;
    let first = search!(post::Entity => TopicId eq topic.id.as_str(), asc CreatedAt)
        .into_select()
        .select_only()
        .column(post::Column::Id)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    post::ActiveModel {
        id: Set(post.id.clone()),
        deleted_at: Set(Some(at)),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    if first.as_ref() == Some(&post.id) {
        topic::ActiveModel {
            id: Set(topic.id.clone()),
            deleted_at: Set(Some(at)),
            ..Default::default()
        }
        .update(&transaction)
        .await?;
    } else {
        touch(&transaction, &topic.id, None).await?;
    }
    transaction.commit().await?;

    // What was written on the site leaves Discord too.
    if let (Some(message_id), Some(thread_id)) = (&post.message_id, &topic.thread_id)
        && post.source == "site"
        && let Some(key) = webhook::key_of(&category)
        && let Err(error) = webhooks::remove_message(&key, message_id, Some(thread_id)).await
    {
        tracing::warn!(%error, post = post.id, "message du forum resté sur Discord");
    }
    visit.tell_readers(&[&topic.id, &category.id]);
    Ok(Json(json!({ "ok": true })).into_response())
}
