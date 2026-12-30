//! What each server wants kept of its changes: remembered, up to ten seconds late.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;

use entities_measures::audit_logger_config::{Entity, Model};

const FRESH_FOR: Duration = Duration::from_secs(10);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

pub(super) enum Family {
    Messages,
    Members,
    Roles,
    Channels,
}

struct Known {
    /// `None` for a server that never asked for it.
    settings: Option<Arc<Model>>,
    read_at: Instant,
}

static KNOWN: LazyLock<Mutex<HashMap<u64, Known>>> = LazyLock::new(Mutex::default);

/// Whether the change is kept, for a server that may leave out some channels and some
/// members.
pub(super) async fn keeps(
    db: &ADb,
    guild: u64,
    family: Family,
    channel: Option<u64>,
    user: Option<u64>,
) -> bool {
    let Some(settings) = of(db, guild).await else {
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

async fn of(db: &ADb, guild: u64) -> Option<Arc<Model>> {
    if let Some(settings) = remembered(guild) {
        return settings;
    }
    let guild_id = guild.to_string();
    let guild_id = guild_id.as_str();
    let read = search!(Entity => GuildId eq guild_id).first(db).await;
    let settings = match read {
        Ok(settings) => settings.map(Arc::new),
        Err(error) => {
            tracing::warn!(%error, guild, "réglages des changements illisibles, rien n'est gardé");
            None
        }
    };
    let known = Known {
        settings: settings.clone(),
        read_at: Instant::now(),
    };
    let mut all = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
    all.insert(guild, known);
    settings
}

/// `None` for who has to read them again; the others go on with what was known.
fn remembered(guild: u64) -> Option<Option<Arc<Model>>> {
    let mut all = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = all.get_mut(&guild)?;
    if known.read_at.elapsed() > FRESH_FOR {
        known.read_at = Instant::now();
        return None;
    }
    Some(known.settings.clone())
}
