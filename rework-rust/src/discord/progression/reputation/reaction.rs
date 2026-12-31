//! Thanking by a reaction under a message, with one of the emojis the server chose
//! (`apps/bot/src/services/community/reputationReaction.ts`).
//!
//! What refuses it says nothing: an answer to each reaction too many would flood the
//! channel. Taking the reaction off doesn't take the thanks back.
use runique::prelude::tokio;
use twilight_model::{channel::message::EmojiReactionType, gateway::event::Event};

use base_discord::{Refusal, requests::messages, server_content::channels};
use discord_shared::{
    checks::failures::Failed,
    language::said_with,
    module::Heard,
    server::{
        progression::{self, Place},
        server_settings::ServerSettings,
    },
};
use guild_core::language;
use guild_reputation::{
    kept_settings::KeptSettings,
    thanks::{self, Thanks},
};

pub async fn thank(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::ReactionAdd(reaction)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let giver = reaction.member.as_ref();
    if giver.is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let emoji = match &reaction.emoji {
        EmojiReactionType::Custom { id, .. } => id.to_string(),
        EmojiReactionType::Unicode { name } => name.clone(),
    };
    let engine = &heard.engine;
    // Most reactions thank nobody: nothing is asked of Discord for them.
    let settings = KeptSettings::lately(engine, guild_id).await?;
    if !settings.reaction_enabled || !settings.reaction_emojis.contains(&emoji) {
        return Ok(());
    }

    let giver_id = reaction.user_id.to_string();
    let channel_id = reaction.channel_id.to_string();
    let message_id = reaction.message_id.to_string();
    let (message, channel) = tokio::try_join!(
        messages::read(&channel_id, &message_id),
        channels::read(&channel_id),
    )
    .map_err(Refusal::from)?;
    let Some(message) = message else {
        return Ok(());
    };
    let author = message.author;
    if message.webhook_id.is_some() || author.bot || author.id == giver_id {
        return Ok(());
    }

    let server = ServerSettings::lately(engine, guild_id).await?;
    let server = (*server).as_ref();
    if let Some(server) = server {
        let roles = giver.iter().flat_map(|member| &member.roles);
        let role_ids: Vec<String> = roles.map(ToString::to_string).collect();
        let place = Place {
            channel_id: &channel_id,
            parent_id: channel
                .as_ref()
                .and_then(|found| found.parent_id.as_deref()),
            is_thread: channel.as_ref().is_some_and(|found| found.is_thread()),
        };
        if progression::is_kept_out(server, &giver_id, &role_ids, Some(place)).await {
            return Ok(());
        }
    }

    let chosen = server.and_then(|row| row.language.as_deref());
    let lang = language::spoken(guild_id, chosen).await;
    let name = channel.as_ref().map(|found| found.name.as_str());
    let name = name.filter(|name| !name.is_empty()).unwrap_or(&channel_id);
    let reason = said_with(lang, "b2_rep_ctx_reason_message", &[("channel", name)]);
    let thanks = Thanks {
        giver_id,
        receiver_id: author.id,
        is_for_a_bot: false,
        reason: Some(reason),
        channel_id: Some(channel_id),
        message_id: Some(message_id),
        reaction_emoji: Some(emoji),
    };
    thanks::give(engine, guild_id, thanks).await?;
    Ok(())
}
