//! The messages: the votes started under the new ones, in the channels the server chose,
//! and what becomes of those deleted.
// Bot: starboardService.ts, `handleStarboardMessage` and `handleStarboardMessageDelete`.
use twilight_model::gateway::event::Event;

use super::threads;
use base_discord::{Refusal, server_content::server};
use discord_shared::{checks::failures::Failed, module::Heard};
use guild_starboard::{
    board::withdrawal, configuration::kept_settings::KeptSettings, voting::emojis,
};

pub async fn start_votes(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let settings = KeptSettings::lately(&heard.engine, guild_id).await?;
    let Some(settings) = settings.as_ref() else {
        return Ok(());
    };
    let chosen = &settings.auto_react_channels;
    if chosen.is_empty() {
        return Ok(());
    }
    let author = &message.author;
    if author.bot {
        let bot_id = server::bot_id().await.map_err(Refusal::from)?;
        if !settings.allow_bots || author.id.to_string() == bot_id {
            return Ok(());
        }
    }

    let channel_id = message.channel_id.to_string();
    if !chosen.contains(&channel_id) {
        if message.channel_type.is_some_and(|kind| !kind.is_thread()) {
            return Ok(());
        }
        let parent_id = threads::parent_of(&channel_id).await;
        let parent_id = parent_id.map_err(Refusal::from)?;
        if !parent_id.is_some_and(|parent_id| chosen.contains(&parent_id)) {
            return Ok(());
        }
    }
    let message_id = message.id.to_string();
    emojis::start_votes(guild_id, settings, &channel_id, &message_id).await;
    Ok(())
}

pub async fn follow_deletion(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    let message_ids: Vec<String> = match &heard.event {
        Event::MessageDelete(deleted) => vec![deleted.id.to_string()],
        Event::MessageDeleteBulk(deleted) => {
            let ids = deleted.ids.iter();
            ids.map(ToString::to_string).collect()
        }
        _ => return Ok(()),
    };
    let engine = &heard.engine;
    let settings = KeptSettings::lately(engine, guild_id).await?;
    let Some(settings) = settings.as_ref() else {
        return Ok(());
    };
    let board_id = settings.board_id();
    withdrawal::follow_deletion(&engine.db, guild_id, &message_ids, board_id).await?;
    Ok(())
}
