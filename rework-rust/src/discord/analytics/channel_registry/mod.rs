//! What the channels are and were (`channelRegistryService.ts`). Discord forgets one that is
//! deleted: the statistics would only have its number left. Each is written down as it is
//! made, renamed and moved, and marked once it is gone. The servers of a network keep
//! theirs together.
mod aligning;

use runique::prelude::*;
use twilight_model::{channel::Channel, gateway::event::Event};

pub use self::aligning::on_server_found;
use base_database::db::{create_or_change, now};
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_measures::guild_channel_record::{ActiveModel, Column, Entity};
use guild_core::network::data_server;

pub async fn on_channel(heard: &Heard) -> Result<(), Failed> {
    // Without a server, it is a private conversation.
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    let db = &heard.engine.db;
    match &heard.event {
        Event::ChannelCreate(channel) => record(db, guild_id, channel).await?,
        Event::ChannelUpdate(channel) => record(db, guild_id, channel).await?,
        Event::ThreadCreate(thread) => record(db, guild_id, thread).await?,
        Event::ThreadUpdate(thread) => record(db, guild_id, thread).await?,
        Event::ChannelDelete(gone) => mark_gone(db, guild_id, gone.id.get()).await?,
        Event::ThreadDelete(gone) => mark_gone(db, guild_id, gone.id.get()).await?,
        _ => {}
    }
    Ok(())
}

/// Who opened a temporary voice channel is written by `discord_temp_voice`, and stays.
async fn record(db: &ADb, guild_id: &str, channel: &Channel) -> Result<(), DbErr> {
    let Some(name) = &channel.name else {
        return Ok(());
    };
    let data_id = data_server(db, guild_id).await;
    let parent_id = channel.parent_id.map(|id| id.to_string());
    let parent_name = match &parent_id {
        Some(parent_id) => name_of(db, &data_id, parent_id).await?,
        None => None,
    };
    let row = ActiveModel {
        guild_id: Set(data_id),
        channel_id: Set(channel.id.to_string()),
        name: Set(name.clone()),
        kind: Set(i32::from(u8::from(channel.kind))),
        parent_id: Set(parent_id),
        parent_name: Set(parent_name),
        deleted_at: Set(None),
        ..Default::default()
    };
    create_or_change(db, row, &[Column::GuildId, Column::ChannelId]).await?;
    Ok(())
}

/// The name written down for the channel.
async fn name_of(db: &ADb, data_id: &str, channel_id: &str) -> Result<Option<String>, DbErr> {
    search!(Entity => GuildId eq data_id, ChannelId eq channel_id)
        .into_select()
        .select_only()
        .column(Column::Name)
        .into_tuple()
        .one(db)
        .await
}

async fn mark_gone(db: &ADb, guild_id: &str, channel: u64) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    mark_all_gone(db, &data_id, vec![channel.to_string()]).await
}

async fn mark_all_gone(db: &ADb, data_id: &str, channel_ids: Vec<String>) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            deleted_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::ChannelId.is_in(channel_ids))
        .filter(Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}
