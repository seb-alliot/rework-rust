//! What was read in the messages: the greeting and the rules.
use runique::{prelude::*, sea_orm::TransactionTrait, utils::aliases::ADb};

use crate::findings::Article;
use base_database::db::{create_or_change, now, read_column};
use base_web::response::Failure;
use entities_servers::{guild, guild_regulation_article as article, welcome_config as welcome};
use guild_core::{hold_server, network::data_server, save};

/// Nothing where newcomers are greeted already: a text was chosen here.
pub async fn write_welcome(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    message: &str,
) -> Result<bool, Failure> {
    let is_on: Option<bool> = read_column::<welcome::Entity, _>(
        db,
        welcome::Column::WelcomeEnabled,
        (welcome::Column::GuildId, guild_id),
    )
    .await?;
    if is_on == Some(true) {
        return Ok(false);
    }
    let row = welcome::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        welcome_enabled: Set(true),
        welcome_channel_id: Set(Some(channel_id.to_string())),
        welcome_message: Set(message.to_string()),
        ..Default::default()
    };
    create_or_change(db, row, &[welcome::Column::GuildId]).await?;
    Ok(true)
}

/// Only where there are none: the order of the articles belongs to who wrote them.
pub async fn write_rules(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    articles: &[Article],
) -> Result<bool, Failure> {
    let data_id = data_server(db, guild_id).await;
    let transaction = db.begin().await?;
    hold_server(&transaction, &data_id).await?;
    let known = article::Entity::find()
        .filter(article::Column::GuildId.eq(data_id.as_str()))
        .count(&transaction)
        .await?;
    if known > 0 {
        return Ok(false);
    }
    let rows: Vec<article::ActiveModel> = (0..)
        .zip(articles)
        .map(|(rank, article)| article::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.clone()),
            title: Set(article.title.clone()),
            description: Set(article.description.clone()),
            emoji: Set(article.emoji.clone()),
            sort_order: Set(rank),
            enabled: Set(true),
            created_at: Set(now()),
            updated_at: Set(now()),
        })
        .collect();
    article::Entity::insert_many(rows)
        .exec_without_returning(&transaction)
        .await?;

    let chosen = guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::RegulationChannelId)
        .into_tuple::<Option<String>>()
        .one(&transaction)
        .await?
        .flatten();
    if chosen.is_none_or(|id| id.is_empty()) {
        let changes = guild::ActiveModel {
            regulation_channel_id: Set(Some(channel_id.to_string())),
            ..Default::default()
        };
        save(&transaction, guild_id, changes).await?;
    }
    transaction.commit().await?;
    Ok(true)
}
