//! The members who enter a voice channel, leave it, or go from one to another.
use runique::prelude::serde_json::json;
use twilight_model::gateway::event::Event;

use crate::launching;
use base_discord::server_content::server;
use discord_shared::{checks::failures::Failed, module::Heard, voices::voice_moves};

pub async fn on_move(heard: &Heard) -> Result<(), Failed> {
    let (Event::VoiceStateUpdate(state), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if state.member.as_ref().is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let left = heard.voice_before.as_deref();
    let Some(seen) = voice_moves::told_by(state, left) else {
        return Ok(());
    };
    let user_id = state.user_id.to_string();
    let entered = state.channel_id.map(|id| id.to_string());
    let entered = entered.as_deref();
    let event = match (left, entered) {
        (None, _) => "voice:join",
        (_, None) => "voice:leave",
        _ => "voice:move",
    };
    // Discord is only asked for the names when they are of use.
    let engine = &heard.engine;
    if !launching::is_wanted(engine, guild_id, event).await {
        return Ok(());
    }
    let (from, to) = (
        name_of(guild_id, left).await,
        name_of(guild_id, entered).await,
    );
    let at = seen.at.and_utc().timestamp_millis();
    // Unknown for who was there before the bot.
    let since = seen.there_since.map(|at| at.and_utc().timestamp_millis());
    let payload = match (left, entered) {
        (None, _) => json!({
            "guildId": guild_id,
            "userId": user_id,
            "channelId": entered,
            "channelName": to,
            "timestamp": at,
        }),
        (_, None) => json!({
            "guildId": guild_id,
            "userId": user_id,
            "channelId": left,
            "channelName": from,
            "durationMs": since.map(|since| at - since),
            "joinTimestamp": since,
            "timestamp": at,
        }),
        // The channel an automation chooses is the one they come in.
        _ => json!({
            "guildId": guild_id,
            "userId": user_id,
            "fromChannelId": left,
            "fromChannelName": from,
            "toChannelId": entered,
            "toChannelName": to,
            "channelId": entered,
            "joinTimestamp": since,
            "timestamp": at,
        }),
    };
    launching::dispatch_soon(engine, guild_id, event, payload);
    Ok(())
}

/// `None` too when Discord can't say it: only the number counts.
async fn name_of(guild_id: &str, channel_id: Option<&str>) -> Option<String> {
    let channel_id = channel_id?;
    let server = server::server(guild_id).await.ok()?;
    let channel = server.as_ref().as_ref()?.channel(channel_id)?;
    Some(channel.name.clone())
}
