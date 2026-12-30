//! The reactions: a vote under a message, or under its copy on the starboard, and those
//! taken off.
// Bot: starboardService.ts, `handleStarboardReaction` and `handleStarboardReactionPurge`.
use twilight_model::{channel::message::EmojiReactionType, gateway::event::Event};

use super::{recounts::count_soon, threads};
use base_discord::Refusal;
use discord_shared::{failures::Failed, module::Heard};
use guild_starboard::{kept_settings::KeptSettings, recount::source_of};

pub async fn follow(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    // Discord doesn't say whether who takes a reaction off is a bot. It doesn't matter: the
    // votes are read again, not added up from here.
    let (channel_id, message_id, emoji) = match &heard.event {
        Event::ReactionAdd(added) => {
            if added.member.as_ref().is_some_and(|member| member.user.bot) {
                return Ok(());
            }
            (added.channel_id, added.message_id, Some(&added.emoji))
        }
        Event::ReactionRemove(gone) => (gone.channel_id, gone.message_id, Some(&gone.emoji)),
        Event::ReactionRemoveEmoji(gone) => (gone.channel_id, gone.message_id, Some(&gone.emoji)),
        Event::ReactionRemoveAll(gone) => (gone.channel_id, gone.message_id, None),
        _ => return Ok(()),
    };
    let engine = &heard.engine;
    let Some(settings) = KeptSettings::read(engine, guild_id).await? else {
        return Ok(());
    };
    let Some(board_id) = settings.board_id() else {
        return Ok(());
    };
    if emoji.is_some_and(|emoji| !settings.is_vote(&key_of(emoji))) {
        return Ok(());
    }

    let (channel_id, message_id) = (channel_id.to_string(), message_id.to_string());
    // A copy stays one after the starboard moved to another channel.
    if let Some((channel_id, message_id)) = source_of(&engine.db, guild_id, &message_id).await? {
        if emoji.is_none() || settings.count_embed_reactions {
            count_soon(engine, guild_id, channel_id, message_id);
        }
        return Ok(());
    }
    if channel_id == board_id {
        return Ok(());
    }
    if emoji.is_some() && settings.sorts_channels() {
        let parent_id = threads::parent_of(&channel_id).await;
        let parent_id = parent_id.map_err(Refusal::from)?;
        if !settings.watches(&channel_id, parent_id.as_deref()) {
            return Ok(());
        }
    }
    count_soon(engine, guild_id, channel_id, message_id);
    Ok(())
}

/// The emoji as the settings keep it.
fn key_of(emoji: &EmojiReactionType) -> String {
    match emoji {
        EmojiReactionType::Custom { id, .. } => id.to_string(),
        EmojiReactionType::Unicode { name } => name.clone(),
    }
}
