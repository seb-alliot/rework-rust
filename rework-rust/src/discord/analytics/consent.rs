//! Whether a server lets what happens on it be counted. Asked at every message: the answer
//! is kept in memory, up to ten seconds late.
use runique::prelude::*;

use crate::ANALYTICS;
use base_memory::short_memory::ShortMemory;
use discord_shared::server::{server_settings::ServerSettings, servers};

const FRESH_FOR: Duration = Duration::from_secs(10);

/// What a server lets be counted.
#[derive(Clone, Copy, Default)]
struct Given {
    is_given: bool,
    /// The words of the messages, which it has to ask for.
    has_words: bool,
}

static KNOWN: LazyLock<ShortMemory<Given>> = LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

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
    KNOWN.forget(guild_id);
}

async fn given(engine: &AEngine, guild_id: &str) -> Given {
    let read = async {
        match ServerSettings::read(engine, guild_id).await {
            Ok(Some(settings)) => Given {
                is_given: settings.analytics_enabled,
                has_words: settings.analytics_enabled && settings.word_stats_enabled,
            },
            Ok(None) => Given::default(),
            Err(error) => {
                tracing::warn!(%error, guild_id, "accord du serveur illisible, rien n'est compté");
                Given::default()
            }
        }
    };
    *KNOWN.recent_anyway(guild_id, read).await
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
