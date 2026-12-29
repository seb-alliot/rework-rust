//! `GET /api/site-admin/{guild_id}/forum`: the forum as its staff sees it: the
//! categories, the latest messages, and the forum channels a category may
//! mirror.
use runique::sea_orm::{JoinType, RelationDef};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::{category, counts_of, topic};
use crate::{SiteMember, forbidden, refused};
use base_database::{data_server::data_server, whole_row::whole_row};
use base_discord::{
    DiscordError,
    rights::permissions::{MANAGE_WEBHOOKS, VIEW_CHANNEL},
    server_content::server::{self, kind},
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_websites::site_forum_post as post;

const RECENT: u64 = 50;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForumAnswer {
    categories: Vec<Value>,
    recent: Vec<Value>,
    forum_channels: Vec<ForumChannel>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForumChannel {
    id: String,
    name: String,
    /// Whether the bot can write there under the name of the members.
    bot_can_manage: bool,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
) -> Result<Response, Failure> {
    if !member.moderate_comments {
        return Err(forbidden());
    }
    let missing = || refused(StatusCode::NOT_FOUND, "site_missing");
    let site = member.site.as_ref().ok_or_else(missing)?;
    let db = &engine.db;
    let (categories, recent) =
        tokio::try_join!(categories(db, &site.id), recent_posts(db, &member.guild_id),)?;
    // Discord out of reach leaves the rest of the page.
    let forum_channels = forum_channels(&member.guild_id)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id = member.guild_id, "salons forum illisibles");
            Vec::new()
        });
    Ok(Json(ForumAnswer {
        categories,
        recent,
        forum_channels,
    })
    .into_response())
}

/// Without the key of their webhook, which writes in the server.
async fn categories(db: &ADb, site_id: &str) -> Result<Vec<Value>, DbErr> {
    let categories = search!(category::Entity => SiteId eq site_id, asc SortOrder, asc CreatedAt)
        .all(db)
        .await?;
    let ids: Vec<&str> = categories.iter().map(|row| row.id.as_str()).collect();
    let counts = counts_of(db, &ids).await?;
    let shown = categories.iter().map(|category| {
        let (topics, last) = counts.get(&category.id).copied().unwrap_or_default();
        let mut row = whole_row(category);
        if let Some(row) = row.as_object_mut() {
            row.remove("webhookToken");
            row.insert("topicCount".to_string(), json!(topics));
            row.insert("lastPostAt".to_string(), json!(last.as_ref().map(iso_date)));
        }
        row
    });
    Ok(shown.collect())
}

/// The latest messages, each with its topic and the category of it.
async fn recent_posts(db: &ADb, guild_id: &str) -> Result<Vec<Value>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let posts = search!(post::Entity => GuildId eq data_id, DeletedAt isnull, desc CreatedAt)
        .limit(RECENT)
        .all(db)
        .await?;
    let topic_ids: HashSet<&str> = posts.iter().map(|post| post.topic_id.as_str()).collect();
    let to_category: RelationDef = topic::Entity::belongs_to(category::Entity)
        .from(topic::Column::CategoryId)
        .to(category::Column::Id)
        .into();
    let topics: Vec<(String, String, bool, bool, String, String)> = topic::Entity::find()
        .select_only()
        .columns([
            topic::Column::Id,
            topic::Column::Title,
            topic::Column::Pinned,
            topic::Column::Locked,
        ])
        .column_as(category::Column::Name, "category_name")
        .column_as(category::Column::Slug, "category_slug")
        .join(JoinType::InnerJoin, to_category)
        .filter(topic::Column::Id.is_in(topic_ids))
        .into_tuple()
        .all(db)
        .await?;
    let topics: HashMap<String, Value> = topics
        .into_iter()
        .map(|(id, title, pinned, locked, name, slug)| {
            let topic = json!({
                "id": id,
                "title": title,
                "pinned": pinned,
                "locked": locked,
                "category": { "name": name, "slug": slug },
            });
            (id, topic)
        })
        .collect();
    let shown = posts.iter().filter_map(|post| {
        let mut row = whole_row(post);
        row["topic"] = topics.get(&post.topic_id)?.clone();
        Some(row)
    });
    Ok(shown.collect())
}

async fn forum_channels(guild_id: &str) -> Result<Vec<ForumChannel>, DiscordError> {
    let known = server::server(guild_id).await?;
    let Some(known) = (*known).as_ref() else {
        return Ok(Vec::new());
    };
    let bot = server::member(guild_id, &server::bot_id().await?).await?;
    let forums = known.channels.iter();
    let forums = forums.filter(|channel| channel.kind == kind::FORUM);
    let shown = forums.map(|channel| ForumChannel {
        id: channel.id.clone(),
        name: channel.name.clone(),
        bot_can_manage: (*bot)
            .as_ref()
            .is_some_and(|bot| known.allows(&channel.id, bot, MANAGE_WEBHOOKS | VIEW_CHANNEL)),
    });
    Ok(shown.collect())
}
