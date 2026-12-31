//! Remembers what the members delete and edit. Those a moderator deletes all at once are
//! left out.
// Bot: messageSnipe.ts.
use runique::prelude::*;
use twilight_model::{channel::Message, gateway::event::Event};

use super::{
    kept_setting,
    live::{self, Live},
};
use base_database::{data_server::data_server, db::now};
use discord_shared::{
    checks::failures::Failed,
    messages::deleted_messages::{self, KeptMessage, Kind},
    module::Heard,
};
use entities_servers::member_profile::Entity;

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    if let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id)
        && is_followed(heard, guild_id, message).await?
    {
        live::remember(message.id.get(), Live::of(message));
    }
    Ok(())
}

pub async fn on_edit(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageUpdate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if !is_followed(heard, guild_id, message).await? {
        return Ok(());
    }
    let id = message.id.get();
    let before = live::recall(id);
    let after = Live::of(message);
    live::remember(id, after.clone());
    // Discord also tells of a link it just drew: the words are the same then.
    let changed = before.filter(|before| !before.is_empty() && before.content != after.content);
    let Some(before) = changed else {
        return Ok(());
    };
    let previous = before.content;
    let edited = Live {
        content: after.content,
        ..before
    };
    keep(heard, guild_id, id, edited, Some(previous)).await;
    Ok(())
}

pub async fn on_deletion(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageDelete(deleted), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let id = deleted.id.get();
    let message = live::recall(id).filter(|message| !message.is_empty());
    if let Some(message) = message
        && kept_setting::is_on(&heard.engine, guild_id).await?
    {
        keep(heard, guild_id, id, message, None).await;
    }
    Ok(())
}

async fn is_followed(heard: &Heard, guild_id: &str, message: &Message) -> Result<bool, DbErr> {
    Ok(!message.author.bot && kept_setting::is_on(&heard.engine, guild_id).await?)
}

/// Deleted, unless it is known what it said before.
async fn keep(
    heard: &Heard,
    guild_id: &str,
    message_id: u64,
    message: Live,
    previous_content: Option<String>,
) {
    let Ok(guild) = guild_id.parse() else {
        return;
    };
    let at = now();
    let author_id = message.author_id.to_string();
    if has_opted_out(&heard.engine.db, guild_id, &author_id).await {
        return;
    }
    let kind = match previous_content {
        Some(_) => Kind::Edited,
        None => Kind::Deleted,
    };
    deleted_messages::keep(KeptMessage {
        kind,
        guild_id: guild,
        channel_id: message.channel_id,
        message_id,
        author_id: message.author_id,
        author_tag: message.author_tag,
        content: message.content,
        previous_content,
        attachment_count: message.attachment_count,
        at,
    });
}

/// By `/opt-out presence`. When it can't be read, they are taken to have.
async fn has_opted_out(db: &ADb, guild_id: &str, user_id: &str) -> bool {
    let data_id = data_server(db, guild_id).await;
    let refused = search!(Entity =>
        GuildId eq data_id.as_str(), UserId eq user_id, PresenceTrackingOptOut eq true)
    .count(db)
    .await;
    match refused {
        Ok(refused) => refused > 0,
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "refus de suivi illisible");
            true
        }
    }
}
