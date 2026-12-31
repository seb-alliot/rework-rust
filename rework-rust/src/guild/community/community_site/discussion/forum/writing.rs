//! `POST /api/site/{site_id}/forum/categories/{category_id}/topics` and
//! `…/topics/{topic_id}/posts`: a member opens a topic, or answers in one. In
//! a mirror, it is sent to Discord first: what Discord refuses isn't kept.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{
    category_of, may_write, pages_of, topic,
    webhook::{self, Where},
};
use crate::audience::{
    activity::reward_participation,
    visitors::{SentBody, Viewer, Visit, a_minute},
};
use base_database::db::{now, short_id};
use base_web::response::Failure;
use base_writing::{format::slug, sent_values::cut_text};
use entities_websites::site_forum_post as post;
use guild_automod::member_texts::verdict;

const LONGEST_TITLE: usize = 100;
const LONGEST_MESSAGE: usize = 2000;
/// What is read of a title before it is cut: a scam at its end still counts.
const LONGEST_READ_TITLE: usize = 120;
const LONGEST_SLUG: usize = 60;

/// Topics and answers together, for each member.
static WRITTEN: LazyLock<RateLimiter> = LazyLock::new(|| a_minute(6));

#[derive(Deserialize)]
pub struct CategoryInPath {
    category_id: String,
}

#[derive(Deserialize)]
pub struct TopicInPath {
    pub topic_id: String,
}

#[derive(Serialize)]
struct Opened {
    ok: bool,
    url: String,
}

#[derive(Serialize)]
struct Answered {
    ok: bool,
    pages: u64,
}

fn text_of(sent: &Value, longest: usize) -> String {
    let text = sent.as_str().unwrap_or_default().replace("\r\n", "\n");
    cut_text(text.trim(), longest).to_string()
}

/// The member writing, when they don't write too often.
async fn writer(visit: &Visit) -> Result<Viewer, Failure> {
    let viewer = visit.member().await?;
    visit.slow_down(&WRITTEN, &viewer.user_id)?;
    Ok(viewer)
}

impl Visit {
    async fn check_words(&self, viewer: &Viewer, text: &str) -> Result<(), Failure> {
        let guild_id = &self.site.guild_id;
        let Some(reason) = verdict(self.db(), guild_id, text).await? else {
            return Ok(());
        };
        let author = &viewer.user_id;
        tracing::info!(%guild_id, author, reason, "message de forum refusé");
        Err(self.refused(StatusCode::UNPROCESSABLE_ENTITY, "site_err_refused"))
    }
}

/// `POST …/categories/{category_id}/topics`: `{ title, content }`.
pub async fn open_topic(
    visit: Visit,
    Path(CategoryInPath { category_id }): Path<CategoryInPath>,
    SentBody(sent): SentBody,
) -> Result<Response, Failure> {
    let viewer = writer(&visit).await?;
    let category = category_of(visit.db(), &visit.site.id, &category_id)
        .await?
        .ok_or_else(|| visit.not_found())?;
    let content = text_of(&sent["content"], LONGEST_MESSAGE);
    let read_title = text_of(&sent["title"], LONGEST_READ_TITLE);
    visit
        .check_words(&viewer, &format!("{read_title}\n{content}"))
        .await?;

    if !may_write(&category, &viewer) || category.staff_topics_only && !viewer.is_staff {
        return Err(visit.no_right());
    }
    let title = cut_text(&read_title, LONGEST_TITLE).replace('\n', " ");
    let missing = |key| visit.refused(StatusCode::BAD_REQUEST, key);
    if title.is_empty() {
        return Err(missing("site_forum_err_title"));
    }
    if content.is_empty() {
        return Err(missing("site_forum_err_content"));
    }

    let on_discord = if webhook::is_mirror(&category) {
        let to = Where::NewThread(&title);
        Some(webhook::send(&visit, &category, &viewer, &content, to).await?)
    } else {
        None
    };
    let (thread_id, message_id) = on_discord.map(|sent| (sent.channel_id, sent.id)).unzip();
    let at = now();
    let transaction = visit.db().begin().await?;
    let opened = topic::ActiveModel {
        id: Set(short_id()),
        category_id: Set(category.id.clone()),
        guild_id: Set(category.guild_id.clone()),
        title: Set(title),
        author_id: Set(viewer.user_id.clone()),
        thread_id: Set(thread_id),
        last_post_at: Set(at),
        last_post_by: Set(Some(viewer.user_id.clone())),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    add_post(&transaction, &opened, &viewer, content, message_id, at).await?;
    transaction.commit().await?;

    visit.tell_readers(&[&category.id]);
    let earned = format!("forum-topic:{}", opened.id);
    reward_participation(&visit.engine, &visit.site.guild_id, &viewer.user_id, earned);
    let url = path_of(&visit.site.slug, &category.slug, &opened);
    Ok(Json(Opened { ok: true, url }).into_response())
}

/// `POST …/topics/{topic_id}/posts`: `{ content }`.
pub async fn answer(
    visit: Visit,
    Path(TopicInPath { topic_id }): Path<TopicInPath>,
    SentBody(sent): SentBody,
) -> Result<Response, Failure> {
    let viewer = writer(&visit).await?;
    let (topic, category) = visit.topic(&topic_id).await?;
    let content = text_of(&sent["content"], LONGEST_MESSAGE);
    visit.check_words(&viewer, &content).await?;

    if !may_write(&category, &viewer) {
        return Err(visit.no_right());
    }
    if topic.locked && !viewer.is_staff {
        return Err(visit.refused(StatusCode::FORBIDDEN, "site_forum_locked"));
    }
    if content.is_empty() {
        return Err(visit.refused(StatusCode::BAD_REQUEST, "site_forum_err_content"));
    }

    let message_id = match topic.thread_id.as_deref() {
        Some(thread_id) if webhook::is_mirror(&category) => {
            let to = Where::Thread(thread_id);
            Some(
                webhook::send(&visit, &category, &viewer, &content, to)
                    .await?
                    .id,
            )
        }
        _ => None,
    };
    let at = now();
    let transaction = visit.db().begin().await?;
    let written = add_post(&transaction, &topic, &viewer, content, message_id, at).await?;
    let count = touch(&transaction, &topic.id, Some((viewer.user_id.as_str(), at))).await?;
    transaction.commit().await?;

    visit.tell_readers(&[&topic.id, &category.id]);
    let earned = format!("forum-post:{written}");
    reward_participation(&visit.engine, &visit.site.guild_id, &viewer.user_id, earned);
    let pages = pages_of(count);
    Ok(Json(Answered { ok: true, pages }).into_response())
}

/// Writes a message of the site in the topic; gives its identifier.
async fn add_post(
    transaction: &DatabaseTransaction,
    topic: &topic::Model,
    viewer: &Viewer,
    content: String,
    message_id: Option<String>,
    at: NaiveDateTime,
) -> Result<String, DbErr> {
    let written = post::ActiveModel {
        id: Set(short_id()),
        topic_id: Set(topic.id.clone()),
        guild_id: Set(topic.guild_id.clone()),
        author_id: Set(viewer.user_id.clone()),
        author_name: Set(viewer.name.clone()),
        author_avatar: Set(viewer.avatar_url.clone()),
        content: Set(content),
        message_id: Set(message_id),
        source: Set("site".to_string()),
        created_at: Set(at),
        ..Default::default()
    }
    .insert(transaction)
    .await?;
    Ok(written.id)
}

/// Counts the messages of the topic again, held meanwhile: two answers at the
/// same time both count. `last` is who just wrote, and when. Gives how many
/// messages it has.
pub(super) async fn touch(
    transaction: &DatabaseTransaction,
    topic_id: &str,
    last: Option<(&str, NaiveDateTime)>,
) -> Result<u64, DbErr> {
    topic::Entity::find_by_id(topic_id)
        .select_only()
        .column(topic::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(transaction)
        .await?;
    let count = search!(post::Entity => TopicId eq topic_id, DeletedAt isnull)
        .into_select()
        .count(transaction)
        .await?;
    // The first message opens the topic: it isn't an answer.
    let answers = i32::try_from(count.saturating_sub(1)).unwrap_or(i32::MAX);
    let mut change = topic::ActiveModel {
        id: Set(topic_id.to_string()),
        reply_count: Set(answers),
        ..Default::default()
    };
    if let Some((by, at)) = last {
        change.last_post_by = Set(Some(by.to_string()));
        change.last_post_at = Set(at);
    }
    change.update(transaction).await?;
    Ok(count)
}

/// Where a topic is read: its identifier, then its title for the reader.
pub(super) fn path_of(site: &str, category: &str, topic: &topic::Model) -> String {
    let base = format!("/s/{site}/forum/{category}/{}", topic.id);
    match slug(&topic.title, LONGEST_SLUG) {
        title if title.is_empty() => base,
        title => format!("{base}-{title}"),
    }
}
