//! What each server wants kept of its changes: remembered, up to ten seconds late.
use runique::prelude::*;

use base_memory::short_memory::ShortMemory;
use entities_measures::audit_logger_config::{Entity, Model};

const FRESH_FOR: Duration = Duration::from_secs(10);

pub(super) enum Family {
    Messages,
    Members,
    Roles,
    Channels,
}

/// `None` for a server that never asked for it.
static KNOWN: LazyLock<ShortMemory<Option<Model>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// Whether the change is kept, for a server that may leave out some channels and some
/// members.
pub(super) async fn keeps(
    db: &ADb,
    guild: u64,
    family: Family,
    channel: Option<u64>,
    user: Option<u64>,
) -> bool {
    let settings = of(db, guild).await;
    let Some(settings) = settings.as_ref() else {
        return false;
    };
    let is_wanted = match family {
        Family::Messages => settings.capture_messages,
        Family::Members => settings.capture_members,
        Family::Roles => settings.capture_roles,
        Family::Channels => settings.capture_channels,
    };
    let is_left_out = |ignored: &Option<Vec<String>>, id: Option<u64>| {
        let id = id.map(|id| id.to_string());
        id.is_some_and(|id| ignored.iter().flatten().any(|ignored| *ignored == id))
    };
    settings.enabled
        && is_wanted
        && !is_left_out(&settings.ignored_channel_ids, channel)
        && !is_left_out(&settings.ignored_user_ids, user)
}

async fn of(db: &ADb, guild: u64) -> Arc<Option<Model>> {
    let guild_id = guild.to_string();
    let read = async {
        let read = search!(Entity => GuildId eq guild_id.as_str()).first(db);
        read.await.unwrap_or_else(|error| {
            tracing::warn!(%error, guild, "réglages des changements illisibles, rien n'est gardé");
            None
        })
    };
    KNOWN.recent_anyway(&guild_id, read).await
}
