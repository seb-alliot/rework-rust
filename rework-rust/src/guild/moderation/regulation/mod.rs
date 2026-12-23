//! The rules of the server.
pub mod article_changes;
pub mod lock;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{common::format::iso_date, entities::guild_regulation_article};

pub async fn articles(db: &ADb, guild_id: &str) -> Result<Vec<Value>, DbErr> {
    let articles = search!(
        guild_regulation_article::Entity => GuildId eq guild_id, asc SortOrder, asc CreatedAt
    )
    .all(db)
    .await?;
    Ok(articles
        .into_iter()
        .map(|article| {
            json!({
                "id": article.id,
                "title": article.title,
                "description": article.description,
                "emoji": article.emoji,
                "sortOrder": article.sort_order,
                "enabled": article.enabled,
                "createdAt": iso_date(&article.created_at),
                "updatedAt": iso_date(&article.updated_at),
            })
        })
        .collect())
}
