//! `/api/dashboard/guilds/{guild_id}/news` and `/api/public/guilds/{guild_id}/news`:
//! the articles the server publishes, and the channel each category is
//! announced in.
//!
//! Their writes are routed to the bot, which posts the articles on Discord. The page
//! has `changes` write what doesn't reach it.
pub mod changes;
pub mod formulaires;
mod routes;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_web::{request::GuildInPath, response::Failure};
use base_writing::format::iso_date;
use entities_channels::{news_article as article, news_category_config as category_channel};
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::{data_server, known_server},
};

/// The module, and its section.
const NEWS: &str = "news";

/// Refuses a server where the module is off and a reader whose role hides
/// the section. Gives the server whose data this one uses.
async fn enter_to_read(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    let rights = Sections::of(db, member, NEWS).await?.rights(NEWS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(NEWS));
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// `GET /news`: every article, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter_to_read(db, &member).await?;
    let articles = article::Entity::find()
        .filter(article::Column::GuildId.eq(data_id))
        .order_by_desc(article::Column::PublishedAt)
        .all(db)
        .await?;
    let articles: Vec<_> = articles.iter().map(article_as_json).collect();
    Ok(Json(articles).into_response())
}

/// `GET /news/category-configs`: the channel of each category, by category.
pub async fn read_category_channels(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter_to_read(db, &member).await?;
    let channels = category_channel::Entity::find()
        .filter(category_channel::Column::GuildId.eq(data_id))
        .order_by_asc(category_channel::Column::Category)
        .all(db)
        .await?;
    let channels: Vec<_> = channels.iter().map(shown_category_channel).collect();
    Ok(Json(channels).into_response())
}

/// `GET /api/public/guilds/{guild_id}/news`: the published articles of a
/// server, the latest first, for anyone.
pub async fn read_public(
    Extension(engine): Extension<AEngine>,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let Some(guild_id) = path.guild_id.as_deref() else {
        let why = t("api.guild_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    // The articles are read before knowing whether the server exists: `data_server`
    // keeps every id it is asked, and anyone may send any here.
    let believed = known_server(guild_id).unwrap_or_else(|| guild_id.to_string());
    let (servers, mut articles) = tokio::try_join!(
        guild::Entity::find_by_id(guild_id).count(db),
        published_articles(db, &believed),
    )?;
    if servers == 0 {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let data_id = data_server(db, guild_id).await;
    if data_id != believed {
        articles = published_articles(db, &data_id).await?;
    }
    let articles: Vec<_> = articles.iter().map(article_as_json).collect();
    Ok(Json(articles).into_response())
}

async fn published_articles(db: &ADb, data_id: &str) -> Result<Vec<article::Model>, DbErr> {
    article::Entity::find()
        .filter(article::Column::GuildId.eq(data_id))
        .filter(article::Column::Published.eq(true))
        .order_by_desc(article::Column::PublishedAt)
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownArticle<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub title: &'a str,
    pub content: &'a str,
    pub summary: Option<&'a str>,
    pub image_url: Option<&'a str>,
    pub author_id: &'a str,
    pub author_name: &'a str,
    pub author_avatar: Option<&'a str>,
    pub is_global: bool,
    pub category: &'a str,
    pub subcategory: &'a str,
    pub published: bool,
    pub published_at: String,
    pub updated_at: String,
}

fn article_as_json(article: &article::Model) -> ShownArticle<'_> {
    ShownArticle {
        id: &article.id,
        guild_id: &article.guild_id,
        title: &article.title,
        content: &article.content,
        summary: article.summary.as_deref(),
        image_url: article.image_url.as_deref(),
        author_id: &article.author_id,
        author_name: &article.author_name,
        author_avatar: article.author_avatar.as_deref(),
        is_global: article.is_global,
        category: &article.category,
        subcategory: &article.subcategory,
        published: article.published,
        published_at: iso_date(&article.published_at),
        updated_at: iso_date(&article.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCategoryChannel<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub category: &'a str,
    pub subcategory: &'a str,
    pub channel_id: &'a str,
    pub created_at: String,
    pub updated_at: String,
}

fn shown_category_channel(channel: &category_channel::Model) -> ShownCategoryChannel<'_> {
    ShownCategoryChannel {
        id: &channel.id,
        guild_id: &channel.guild_id,
        category: &channel.category,
        subcategory: &channel.subcategory,
        channel_id: &channel.channel_id,
        created_at: iso_date(&channel.created_at),
        updated_at: iso_date(&channel.updated_at),
    }
}
