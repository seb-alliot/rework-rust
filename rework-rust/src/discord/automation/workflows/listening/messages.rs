//! The messages written, changed, removed and pinned. Those of the bots start nothing.
// Bot: messageEdit.ts.
use runique::prelude::{AEngine, serde_json::json};
use twilight_model::{
    channel::message::{MessageFlags, MessageType},
    gateway::event::Event,
};

use super::{in_ms, message_memory, now_ms, reaction_counts, start};
use crate::launching::is_wanted;
use discord_shared::{checks::failures::Failed, module::Heard, sending::calls::tag_of};

const CHANGED: &str = "message:update";
const REMOVED: &str = "message:delete";
/// Discord also tells of a link it just drew under a message changed long ago: its date is
/// the old one then.
const JUST_CHANGED_MS: i64 = 60_000;

/// Whether what the messages say must be remembered.
async fn is_followed(engine: &AEngine, guild_id: &str) -> bool {
    is_wanted(engine, guild_id, CHANGED).await || is_wanted(engine, guild_id, REMOVED).await
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let engine = &heard.engine;
    if is_wanted(engine, guild_id, super::reactions::ADDED).await {
        reaction_counts::begin(message.id.get());
    }
    if message.author.bot {
        return Ok(());
    }
    if is_followed(engine, guild_id).await {
        message_memory::remember(message);
    }

    let channel_id = message.channel_id.to_string();
    let author_id = message.author.id.to_string();
    let sent_at = in_ms(message.timestamp);
    start(heard, guild_id, "message:new", || {
        let is_for_one = message
            .flags
            .is_some_and(|flags| flags.contains(MessageFlags::EPHEMERAL));
        json!({
            "guildId": guild_id,
            "channelId": channel_id,
            "authorId": author_id,
            "authorTag": tag_of(&message.author),
            "content": message.content,
            "isBot": false,
            "isCommand": message.content.starts_with('/'),
            "hasReference": message.reference.is_some(),
            "messageId": message.id.to_string(),
            "attachmentCount": message.attachments.len(),
            "isInteraction": message.interaction_metadata.is_some() || is_for_one,
            "timestamp": sent_at,
        })
    })
    .await;

    // The notice of a pin: its author is who pins, and it refers to the message pinned.
    let pinned = message.reference.as_ref().and_then(|to| to.message_id);
    if message.kind == MessageType::ChannelMessagePinned
        && let Some(pinned) = pinned
    {
        start(heard, guild_id, "message:pinned", || {
            json!({
                "guildId": guild_id,
                "channelId": channel_id,
                "messageId": pinned.to_string(),
                "userId": author_id,
                "timestamp": sent_at,
            })
        })
        .await;
    }
    Ok(())
}

pub async fn on_edit(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageUpdate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if message.author.bot || !is_followed(&heard.engine, guild_id).await {
        return Ok(());
    }
    let before = message_memory::recall(message.id.get()).map(|before| before.content);
    message_memory::remember(message);

    let now = now_ms();
    let edited_at = message.edited_timestamp.map(in_ms);
    let is_recent = edited_at.is_some_and(|at| now - at <= JUST_CHANGED_MS);
    if !is_recent || before.as_ref() == Some(&message.content) {
        return Ok(());
    }
    start(heard, guild_id, CHANGED, || {
        json!({
            "guildId": guild_id,
            "channelId": message.channel_id.to_string(),
            "authorId": message.author.id.to_string(),
            "messageId": message.id.to_string(),
            "oldContent": before,
            "newContent": message.content,
            "editedTimestamp": edited_at,
            "timestamp": now,
        })
    })
    .await;
    Ok(())
}

pub async fn on_deletion(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageDelete(gone), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    // Without its author, there is no member to do anything about.
    let Some(message) = message_memory::recall(gone.id.get()) else {
        return Ok(());
    };
    start(heard, guild_id, REMOVED, || {
        json!({
            "guildId": guild_id,
            "channelId": gone.channel_id.to_string(),
            "authorId": message.author_id,
            "authorTag": message.author_tag,
            "messageId": gone.id.to_string(),
            "content": message.content,
            "timestamp": now_ms(),
        })
    })
    .await;
    Ok(())
}
