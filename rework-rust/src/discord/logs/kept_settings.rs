//! What each message asks of the settings of its server: they are kept in memory, up to ten
//! seconds late.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::server_part::ServerPart;
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::kept_as;
use entities_servers::guild;

const FRESH_FOR: Duration = Duration::from_secs(10);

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

static KNOWN: LazyLock<ShortMemory<Option<Arc<KeptSettings>>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// `None` for a server the database doesn't know, or can't tell of: what it may have left
/// out isn't written.
pub async fn of(engine: &AEngine, guild_id: &str) -> Option<Arc<KeptSettings>> {
    let read = async {
        let saved = read(engine, guild_id).await.unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "réglages des journaux illisibles, rien n'est écrit");
            None
        });
        saved.map(|saved| Arc::new(KeptSettings::from(saved)))
    };
    (*KNOWN.recent_anyway(guild_id, read).await).clone()
}

async fn read(engine: &AEngine, guild_id: &str) -> Result<Option<Saved>, DbErr> {
    let kept = kept_as::<Saved>(engine, &format!("guild:{guild_id}:config")).await;
    if kept.is_some() {
        return Ok(kept);
    }
    Saved::of_server(&engine.db, guild_id).await
}
