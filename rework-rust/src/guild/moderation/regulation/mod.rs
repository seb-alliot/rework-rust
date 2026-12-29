//! The rules of the server.
pub mod article_changes;
pub mod lock;
pub mod publication;

use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use base_writing::format::iso_date;
use entities_servers::guild_regulation_article;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedArticle {
    pub id: String,
    pub title: String,
    pub description: String,
    pub emoji: Option<String>,
    pub sort_order: i32,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub async fn articles(db: &ADb, guild_id: &str) -> Result<Vec<ListedArticle>, DbErr> {
    let articles = search!(
        guild_regulation_article::Entity => GuildId eq guild_id, asc SortOrder, asc CreatedAt
    )
    .all(db)
    .await?;
    Ok(articles
        .into_iter()
        .map(|article| ListedArticle {
            id: article.id,
            title: article.title,
            description: article.description,
            emoji: article.emoji,
            sort_order: article.sort_order,
            enabled: article.enabled,
            created_at: iso_date(&article.created_at),
            updated_at: iso_date(&article.updated_at),
        })
        .collect())
}
