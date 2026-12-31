//! The thread a configuration opens on a message.
use runique::prelude::tracing;
use twilight_model::channel::message::MessageFlags;

use super::{Received, has_flag};
use base_discord::{
    DiscordError, Refusal,
    rights::permissions::{CREATE_PUBLIC_THREADS, SEND_MESSAGES_IN_THREADS},
    server_content::threads::{self, NewThread},
};
use discord_shared::checks::failures::Failed;
use guild_channels::threads::auto_threads::{
    applied::{AutoThread, Facts},
    opened,
};
use guild_core::language;

pub async fn open(
    received: &Received<'_>,
    config: &AutoThread,
    facts: &Facts,
) -> Result<(), Failed> {
    let Received {
        engine,
        guild_id,
        channel_id,
        message_id,
        message,
        server,
        bot,
    } = received;
    let needed = CREATE_PUBLIC_THREADS | SEND_MESSAGES_IN_THREADS;
    let has_one = message.thread.is_some() || has_flag(message, MessageFlags::HAS_THREAD);
    if has_one || !server.allows(channel_id, bot, needed) {
        return Ok(());
    }

    let db = &engine.db;
    // Taken before the thread is open, for two messages at once not to share it.
    let Some(number) = opened::take_number(db, config.id()).await? else {
        return Ok(());
    };
    let lang = language::spoken_on(db, guild_id).await;
    let name = config.thread_name(facts, lang, number);
    let chosen = config.chosen();
    let thread = NewThread {
        name: &name,
        minutes_before_archive: u32::try_from(chosen.archive_minutes).ok(),
        ..NewThread::default()
    };
    let reason = format!("Fil automatique ({})", chosen.name);
    match threads::open_on(channel_id, message_id, &thread, &reason).await {
        Ok(thread_id) => {
            let author_id = facts.author_id.clone();
            opened::remember(db, guild_id, thread_id, config.id(), author_id).await?;
            Ok(())
        }
        // The message is gone, or is one of those Discord writes itself.
        Err(error @ DiscordError::Refused(_)) => {
            tracing::warn!(%error, guild_id, channel_id, message_id, "fil automatique non ouvert");
            opened::give_back_number(db, config.id(), number).await?;
            Ok(())
        }
        // It may be open all the same: its number stays taken.
        Err(error) => Err(Refusal::from(error).into()),
    }
}
