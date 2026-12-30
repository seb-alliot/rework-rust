//! Who mentions somebody then removes the mention, or the whole message, before it was
//! seen: the channel and the journals are told, and the author may be warned.
// Bot: autoModService.ts, `handleGhostPingDelete`, `handleGhostPingUpdate`.
mod alert;
mod exemptions;
mod recent_mentions;
mod settings;

use std::sync::Arc;

use runique::{
    chrono::TimeDelta,
    prelude::{AEngine, Duration, tokio, tracing},
};
use twilight_model::gateway::event::Event;

use base_discord::server_content::{
    audit_log::{self, Kind},
    server,
};
use discord_shared::{failures::Failed, module::Heard};

use self::recent_mentions::{Mentioning, Targets};
use crate::refused;

/// Past it, the mention had time to be seen.
const LONGEST_AGE: TimeDelta = TimeDelta::hours(1);
/// Discord writes its journal a little after the message is gone.
const JOURNAL_IS_LATE: Duration = Duration::from_millis(500);
const JUST_WRITTEN: TimeDelta = TimeDelta::seconds(5);
const LAST_ENTRIES: u8 = 5;

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let engine = &heard.engine;
    match (&heard.guild_id, &heard.event) {
        (Some(guild_id), Event::MessageCreate(message)) => {
            let Some(mentioning) = Mentioning::of(message) else {
                return Ok(());
            };
            if settings::is_on_lately(&engine.db, guild_id).await? {
                recent_mentions::remember(message.id.get(), Arc::new(mentioning));
            }
            Ok(())
        }
        (Some(guild_id), Event::MessageUpdate(message)) => {
            let now = Mentioning::of(message).map(Arc::new);
            let id = message.id.get();
            let Some(before) = recent_mentions::replace(id, now.clone()) else {
                // Nothing was mentioned before, as far as is known.
                if let Some(now) = now
                    && settings::is_on_lately(&engine.db, guild_id).await?
                {
                    recent_mentions::remember(id, now);
                }
                return Ok(());
            };
            let left = now.map(|now| now.targets.clone()).unwrap_or_default();
            let gone = before.targets.without(&left);
            follow(engine, guild_id, &before, gone, How::Edited).await
        }
        (Some(guild_id), Event::MessageDelete(message)) => {
            let Some(before) = recent_mentions::of(message.id.get()) else {
                return Ok(());
            };
            let gone = before.targets.clone();
            follow(engine, guild_id, &before, gone, How::Deleted).await
        }
        _ => Ok(()),
    }
}

/// How the mention went.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Edited,
    Deleted,
}

/// Tells of the mentions `gone`, unless the author may do so or didn't do it.
async fn follow(
    engine: &AEngine,
    guild_id: &str,
    message: &Arc<Mentioning>,
    gone: Targets,
    how: How,
) -> Result<(), Failed> {
    let is_old = message.age().is_none_or(|age| age > LONGEST_AGE);
    if gone.is_empty() || is_old {
        return Ok(());
    }
    let db = &engine.db;
    let Some(settings) = settings::read(db, guild_id).await? else {
        return Ok(());
    };
    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    if exemptions::is_exempt(db, server, message, &settings).await? {
        return Ok(());
    }
    if how == How::Deleted && was_removed_by_another(guild_id, message).await {
        return Ok(());
    }
    alert::raise(db, server, message, gone, how, &settings.ghost_ping_action).await
}

/// Whether the journal of the server names somebody else than the author. Out of reach, it
/// doesn't clear them.
async fn was_removed_by_another(guild_id: &str, message: &Mentioning) -> bool {
    tokio::time::sleep(JOURNAL_IS_LATE).await;
    let entries = match audit_log::last(guild_id, Kind::MessageDeleted, LAST_ENTRIES).await {
        Ok(entries) => entries,
        Err(error) => {
            tracing::debug!(%error, guild_id, "journal d'audit illisible pour un ghost ping");
            return false;
        }
    };
    let removal = entries.iter().find(|entry| {
        entry.is_within(JUST_WRITTEN)
            && entry.target_id.as_deref() == Some(message.author_id.as_str())
            && entry.channel_id() == Some(message.channel_id.as_str())
    });
    removal.is_some_and(|entry| entry.user_id.as_deref() != Some(message.author_id.as_str()))
}
