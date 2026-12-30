//! Whether a server lets what happens on it be counted. Asked at every message: the answer
//! is kept in memory, up to ten seconds late.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;

use crate::ANALYTICS;
use discord_shared::{server_settings::ServerSettings, servers};

const FRESH_FOR: Duration = Duration::from_secs(10);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

/// What a server lets be counted.
#[derive(Clone, Copy, Default)]
struct Given {
    is_given: bool,
    /// The words of the messages, which it has to ask for.
    has_words: bool,
}

struct Known {
    given: Given,
    read_at: Instant,
}

static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Mutex::default);

/// `false` too for a server the database doesn't know, or can't tell of: what may have been
/// refused isn't counted.
pub async fn is_given(engine: &AEngine, guild_id: &str) -> bool {
    given(engine, guild_id).await.is_given
}

/// The same for the words of the messages: all the rest off, they aren't counted either.
pub async fn is_given_for_words(engine: &AEngine, guild_id: &str) -> bool {
    given(engine, guild_id).await.has_words
}

/// The server just changed its mind.
pub fn forget(guild_id: &str) {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.remove(guild_id);
}

async fn given(engine: &AEngine, guild_id: &str) -> Given {
    if let Some(given) = remembered(guild_id) {
        return given;
    }
    let given = match ServerSettings::read(engine, guild_id).await {
        Ok(Some(settings)) => Given {
            is_given: settings.analytics_enabled,
            has_words: settings.analytics_enabled && settings.word_stats_enabled,
        },
        Ok(None) => Given::default(),
        Err(error) => {
            tracing::warn!(%error, guild_id, "accord du serveur illisible, rien n'est compté");
            Given::default()
        }
    };
    let read_at = Instant::now();
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
    known.insert(guild_id.to_string(), Known { given, read_at });
    given
}

/// `None` for who has to read it again; the others go on with what was known.
fn remembered(guild_id: &str) -> Option<Given> {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_mut(guild_id)?;
    if known.read_at.elapsed() > FRESH_FOR {
        known.read_at = Instant::now();
        return None;
    }
    Some(known.given)
}

/// [`is_given`] on a server that also runs the module, for what is heard even where it is
/// off.
pub async fn is_counted(engine: &AEngine, guild_id: &str) -> bool {
    match servers::ran_lately(engine, guild_id, ANALYTICS).await {
        Ok(is_on) => is_on && is_given(engine, guild_id).await,
        Err(error) => {
            tracing::error!(%error, guild_id, "module impossible à vérifier");
            false
        }
    }
}
