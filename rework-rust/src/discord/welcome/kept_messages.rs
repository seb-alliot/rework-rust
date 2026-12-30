//! The welcome messages of the last day, removed when their member leaves. A channel and a
//! message are of one server: each keeps its own lines, even inside a network.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::OnConflict;

use base_database::db::now;
use base_discord::{DiscordError, requests::messages, server_content::channels};
use entities_servers::welcome_message::{ActiveModel, Column, Entity};

const QUICK_DEPARTURE: TimeDelta = TimeDelta::hours(24);

/// Keeps where the member was greeted, and forgets the lines of the server that can't
/// serve any more.
pub async fn remember(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    channel_id: &str,
    message_id: &str,
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    Entity::delete_many()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::CreatedAt.lt(now() - QUICK_DEPARTURE))
        .exec(&transaction)
        .await?;
    Entity::insert(ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        message_id: Set(message_id.to_string()),
        created_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([Column::GuildId, Column::UserId])
            .update_columns([Column::ChannelId, Column::MessageId, Column::CreatedAt])
            .to_owned(),
    )
    .exec_without_returning(&transaction)
    .await?;
    transaction.commit().await
}

/// Removes the welcome of who leaves within a day.
pub async fn take_back(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    let kept = search!(Entity => GuildId eq guild_id, UserId eq user_id)
        .first(db)
        .await?;
    let Some(kept) = kept else {
        return Ok(());
    };
    if now() - kept.created_at < QUICK_DEPARTURE
        && let Err(error) = remove(guild_id, &kept.channel_id, &kept.message_id).await
    {
        tracing::warn!(%error, guild_id, user_id, "bienvenue d'un membre reparti non retirée");
    }
    Entity::delete_many()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(())
}

async fn remove(guild_id: &str, channel_id: &str, message_id: &str) -> Result<(), DiscordError> {
    if channels::to_write_in(guild_id, channel_id).await?.is_some() {
        messages::remove(channel_id, message_id, "").await?;
    }
    Ok(())
}
