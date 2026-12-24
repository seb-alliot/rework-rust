//! `/api/dashboard/guilds/{guild_id}/news` and `/api/public/guilds/{guild_id}/news`:
//! the articles the server publishes, and the channel each category is
//! announced in.
//!
//! Their writes are routed to the bot, which posts the articles on Discord. The page
//! has `changes` write what doesn't reach it.
pub mod changes;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{
    common::{format::iso_date, request::GuildInPath, response::Failure},
    entities::{guild, news_article as article, news_category_config as category_channel},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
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
    let articles: Vec<Value> = articles.iter().map(shown).collect();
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
    let channels: Vec<Value> = channels.iter().map(shown_category_channel).collect();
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
    if guild::Entity::find_by_id(guild_id).count(db).await? == 0 {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let articles = article::Entity::find()
        .filter(article::Column::GuildId.eq(data_server(db, guild_id).await))
        .filter(article::Column::Published.eq(true))
        .order_by_desc(article::Column::PublishedAt)
        .all(db)
        .await?;
    let articles: Vec<Value> = articles.iter().map(shown).collect();
    Ok(Json(articles).into_response())
}

fn shown(article: &article::Model) -> Value {
    json!({
        "id": article.id,
        "guildId": article.guild_id,
        "title": article.title,
        "content": article.content,
        "summary": article.summary,
        "imageUrl": article.image_url,
        "authorId": article.author_id,
        "authorName": article.author_name,
        "authorAvatar": article.author_avatar,
        "isGlobal": article.is_global,
        "category": article.category,
        "subcategory": article.subcategory,
        "published": article.published,
        "publishedAt": iso_date(&article.published_at),
        "updatedAt": iso_date(&article.updated_at),
    })
}

fn shown_category_channel(channel: &category_channel::Model) -> Value {
    json!({
        "id": channel.id,
        "guildId": channel.guild_id,
        "category": channel.category,
        "subcategory": channel.subcategory,
        "channelId": channel.channel_id,
        "createdAt": iso_date(&channel.created_at),
        "updatedAt": iso_date(&channel.updated_at),
    })
}
