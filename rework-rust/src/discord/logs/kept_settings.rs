//! What each message asks of the settings of its server: they are kept in memory, up to ten
//! seconds late.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use base_redis::shared_with_bot::kept_as;
use entities_servers::guild;

const FRESH_FOR: Duration = Duration::from_secs(10);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

/// As the TypeScript bot keeps them, with the whole row.
#[derive(Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
struct Saved {
    #[serde(default)]
    log_ignored_channel_ids: Option<Vec<String>>,
    message_logging_enabled: bool,
    #[serde(default)]
    message_logging_ignored_channels: Option<Vec<String>>,
}

pub struct KeptSettings {
    /// The channels left out of the journals.
    ignored: HashSet<u64>,
    is_archiving: bool,
    /// The channels left out of the archive.
    unarchived: HashSet<u64>,
}

impl KeptSettings {
    /// `place` is the channel a thread was opened in: it follows it.
    pub fn is_ignored(&self, channel: u64, place: u64) -> bool {
        self.ignored.contains(&channel) || self.ignored.contains(&place)
    }

    pub fn is_archiving(&self) -> bool {
        self.is_archiving
    }

    pub fn archives(&self, channel: u64, place: u64) -> bool {
        let is_left_out = self.unarchived.contains(&channel) || self.unarchived.contains(&place);
        self.is_archiving && !is_left_out
    }
}

impl From<Saved> for KeptSettings {
    fn from(saved: Saved) -> Self {
        let ids = |ids: Option<Vec<String>>| {
            let ids = ids.into_iter().flatten();
            ids.filter_map(|id| id.parse().ok()).collect()
        };
        Self {
            ignored: ids(saved.log_ignored_channel_ids),
            is_archiving: saved.message_logging_enabled,
            unarchived: ids(saved.message_logging_ignored_channels),
        }
    }
}

struct Known {
    settings: Option<Arc<KeptSettings>>,
    read_at: Instant,
}

static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Mutex::default);

/// `None` for a server the database doesn't know, or can't tell of: what it may have left
/// out isn't written.
pub async fn of(engine: &AEngine, guild_id: &str) -> Option<Arc<KeptSettings>> {
    if let Some(settings) = remembered(guild_id) {
        return settings;
    }
    let settings = match read(engine, guild_id).await {
        Ok(saved) => saved.map(|saved| Arc::new(KeptSettings::from(saved))),
        Err(error) => {
            tracing::warn!(%error, guild_id, "réglages des journaux illisibles, rien n'est écrit");
            None
        }
    };
    let read_at = Instant::now();
    let known = Known {
        settings: settings.clone(),
        read_at,
    };
    let mut all = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
    all.insert(guild_id.to_string(), known);
    settings
}

async fn read(engine: &AEngine, guild_id: &str) -> Result<Option<Saved>, DbErr> {
    let kept = kept_as::<Saved>(engine, &format!("guild:{guild_id}:config")).await;
    if kept.is_some() {
        return Ok(kept);
    }
    guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(&engine.db)
        .await
}

/// `None` for who has to read them again; the others go on with what was known.
fn remembered(guild_id: &str) -> Option<Option<Arc<KeptSettings>>> {
    let mut all = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = all.get_mut(guild_id)?;
    if known.read_at.elapsed() > FRESH_FOR {
        known.read_at = Instant::now();
        return None;
    }
    Some(known.settings.clone())
}
