//! The channel a server sends those who are away to. Discord only says it with the server
//! itself: asked at most every ten minutes, and only where members are in voice.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::{Deserialize, Duration, HashMap, LazyLock, tracing};

use base_discord::{DiscordError, requests::api::as_bot};

const FRESH_FOR: Duration = Duration::from_secs(600);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(3600);

/// The channel of each server, `None` when it has none, and when it was read.
type Known = HashMap<String, (Option<String>, Instant)>;

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

/// Fails when Discord can't be asked and nothing was known.
pub async fn of(guild_id: &str) -> Result<Option<String>, DiscordError> {
    #[derive(Deserialize)]
    struct Described {
        afk_channel_id: Option<String>,
    }

    let before = {
        let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(guild_id).cloned()
    };
    if let Some((channel_id, read_at)) = &before
        && read_at.elapsed() < FRESH_FOR
    {
        return Ok(channel_id.clone());
    }
    match as_bot::<Described>(&format!("/guilds/{guild_id}")).await {
        Ok(Described { afk_channel_id }) => {
            let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
            known.retain(|_, (_, read_at)| read_at.elapsed() < FORGOTTEN_AFTER);
            let read = (afk_channel_id.clone(), Instant::now());
            known.insert(guild_id.to_string(), read);
            Ok(afk_channel_id)
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, "salon d'inactivité illisible");
            before.map(|(channel_id, _)| channel_id).ok_or(error)
        }
    }
}
