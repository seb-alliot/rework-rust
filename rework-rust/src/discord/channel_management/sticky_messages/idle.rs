//! The pinned messages posted again once their channel is quiet: each message starts the
//! wait again. A restart forgets it, until the next message.
use std::sync::{Mutex, PoisonError};

use runique::{prelude::*, tokio::task::AbortHandle};

use crate::{AUTO_THREAD, failed};
use base_bot::presence;
use discord_shared::{failures::Failed, owner, servers};
use guild_channels::management::pinned::{
    kept::{self, KeptSticky},
    of_channel,
    recognised::is_after,
};

struct Wait {
    /// The message that started it.
    message_id: String,
    run: AbortHandle,
}

/// By channel.
static WAITS: LazyLock<Mutex<HashMap<String, Wait>>> = LazyLock::new(Mutex::default);

/// What to post once the wait ends.
struct Awaited {
    engine: AEngine,
    guild_id: String,
    channel_id: String,
    message_id: String,
    minutes: i32,
}

pub fn wait_again(
    engine: &AEngine,
    guild_id: &str,
    channel_id: String,
    message_id: String,
    sticky: &KeptSticky,
) {
    let awaited = Awaited {
        engine: engine.clone(),
        guild_id: guild_id.to_string(),
        channel_id: channel_id.clone(),
        message_id: message_id.clone(),
        minutes: sticky.idle_repost_minutes,
    };
    // Held until the wait is written down: it can't end before.
    let mut waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner);
    let run = tokio::spawn(awaited.post_in_time()).abort_handle();
    if let Some(before) = waits.insert(channel_id, Wait { message_id, run }) {
        before.run.abort();
    }
}

impl Awaited {
    async fn post_in_time(self) {
        let minutes = u64::try_from(self.minutes).unwrap_or_default();
        tokio::time::sleep(Duration::from_secs(minutes * 60)).await;
        // From here on, another message no longer stops it.
        if !self.is_last() {
            return;
        }
        if let Err(failure) = self.post().await {
            let (guild_id, channel_id) = (&self.guild_id, &self.channel_id);
            tracing::error!(%failure, guild_id, channel_id, "message épinglé non renvoyé après inactivité");
        }
    }

    fn is_last(&self) -> bool {
        let mut waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner);
        let wait = waits.get(&self.channel_id);
        let is_last = wait.is_some_and(|wait| wait.message_id == self.message_id);
        if is_last {
            waits.remove(&self.channel_id);
        }
        is_last
    }

    /// Everything may have changed since: the bot that answers, the module, the message.
    async fn post(&self) -> Result<(), Failed> {
        let (engine, guild_id) = (&self.engine, self.guild_id.as_str());
        let is_ours =
            !presence::is_blocked() && owner::has(AUTO_THREAD) && servers::is_served_here(guild_id);
        if !is_ours || !servers::ran_lately(engine, guild_id, AUTO_THREAD).await? {
            return Ok(());
        }
        let Some(sticky) = of_channel(&engine.db, guild_id, &self.channel_id).await? else {
            return Ok(());
        };
        let now = KeptSticky::from(&sticky);
        let shown = now.last_message_id.as_deref();
        let is_below = shown.is_some_and(|shown| is_after(shown, &self.message_id));
        if now.is_pinned() && now.idle_repost_minutes == self.minutes && !is_below {
            kept::bring_down(engine, sticky).await.map_err(failed)?;
        }
        Ok(())
    }
}
