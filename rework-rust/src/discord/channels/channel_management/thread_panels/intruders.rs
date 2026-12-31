//! The members banned from a thread who write in it: anybody may come back in a public one.
use runique::prelude::tracing;
use twilight_model::gateway::event::Event;

use base_discord::requests::messages;
use discord_shared::{checks::failures::Failed, module::Heard};
use guild_channels::threads::thread_panels::{banned, on_discord};

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let is_thread = message.channel_type.is_none_or(|kind| kind.is_thread());
    if message.author.bot || !is_thread {
        return Ok(());
    }
    let banned = banned::on_server(&heard.engine, guild_id).await?;
    let thread_id = message.channel_id.to_string();
    let Some(banned) = banned.get(&thread_id) else {
        return Ok(());
    };
    let member_id = message.author.id.to_string();
    if !banned.contains(&member_id) {
        return Ok(());
    }
    // One may fail without the other.
    let message_id = message.id.to_string();
    if let Err(error) = messages::remove(&thread_id, &message_id, "").await {
        tracing::warn!(%error, guild_id, thread_id, "message d'un banni du fil non retiré");
    }
    if let Err(error) = on_discord::remove_member(&thread_id, &member_id).await {
        tracing::warn!(%error, guild_id, thread_id, "banni non retiré du fil");
    }
    Ok(())
}
