//! The messages kept at the bottom of a channel (`stickyMessageService.ts`): posted again
//! after so many messages, or once the channel is quiet.
mod below;
mod idle;

use runique::prelude::*;
use twilight_model::gateway::event::Event;

use crate::{answers_interaction, failed};
use base_discord::{Refusal, server_content::server::bot_id};
use discord_shared::{failures::Failed, module::Heard, servers};
use guild_channels::management::pinned::{
    expiry,
    kept::{self, KeptSticky},
    of_channel,
};
use guild_core::provisioning::UnderWay;

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if answers_interaction(message) {
        return Ok(());
    }
    let engine = &heard.engine;
    let stickies = kept::on_server(engine, guild_id).await?;
    let channel_id = message.channel_id.to_string();
    let here = stickies.iter().find(|one| one.channel_id == channel_id);
    let Some(sticky) = here.filter(|sticky| sticky.is_pinned()) else {
        below::forget(&channel_id);
        return Ok(());
    };
    // Its own message would bring it back down for ever.
    let webhook_id = message.webhook_id.map(|id| id.to_string());
    if sticky.is_written_by(webhook_id.as_deref()) {
        return Ok(());
    }
    if message.author.bot {
        let bot_id = bot_id().await.map_err(Refusal::from)?;
        if message.author.id.to_string() == bot_id {
            return Ok(());
        }
    }

    let message_id = message.id.to_string();
    if sticky.idle_repost_minutes > 0 {
        idle::wait_again(engine, guild_id, channel_id, message_id, sticky);
        return Ok(());
    }
    below::add(&channel_id, message_id);
    if is_due(sticky) {
        bring_down(engine, guild_id, &channel_id).await?;
    }
    Ok(())
}

/// Whether enough messages are below it, and it was posted long enough ago.
fn is_due(sticky: &KeptSticky) -> bool {
    let shown = sticky.last_message_id.as_deref();
    below::count(&sticky.channel_id, shown) >= sticky.threshold() && !sticky.is_resting()
}

/// Posts it again, if it is still due by what the database says now.
async fn bring_down(engine: &AEngine, guild_id: &str, channel_id: &str) -> Result<(), Failed> {
    // Two messages at once bring it down a single time.
    let Some(_turn) = UnderWay::start(&format!("sticky-due:{channel_id}")) else {
        return Ok(());
    };
    let Some(sticky) = of_channel(&engine.db, guild_id, channel_id).await? else {
        return Ok(());
    };
    let now = KeptSticky::from(&sticky);
    if now.is_pinned() && now.idle_repost_minutes <= 0 && is_due(&now) {
        kept::bring_down(engine, sticky).await.map_err(failed)?;
    }
    Ok(())
}

/// Each minute, takes away those whose last day has come, even where the module is off:
/// they would stay for good.
pub async fn take_away_ended(engine: &AEngine) -> Result<(), Failed> {
    for sticky in expiry::due(&engine.db).await? {
        let guild_id = &sticky.guild_id;
        if !servers::is_still_served(guild_id).await {
            continue;
        }
        if let Err(error) = expiry::end(engine, &sticky).await {
            let channel_id = &sticky.channel_id;
            tracing::error!(%error, guild_id, channel_id, "message épinglé terminé non retiré");
        }
    }
    Ok(())
}
