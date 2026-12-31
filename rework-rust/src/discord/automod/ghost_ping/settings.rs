//! Whether a server watches for the mentions removed, and what it does then.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_memory::short_memory::ShortMemory;
use entities_protection::auto_mod_config;

/// How long it is believed without reading it again: this is asked at every mention.
const FRESH_FOR: Duration = Duration::from_secs(10);

#[derive(DerivePartialModel)]
#[sea_orm(entity = "auto_mod_config::Entity")]
pub struct Settings {
    ghost_ping_enabled: bool,
    /// `ALERT`, or `WARN` for a warn besides.
    pub ghost_ping_action: String,
    pub bypass_roles: Option<Vec<String>>,
    pub bypass_channels: Option<Vec<String>>,
}

static KNOWN: LazyLock<ShortMemory<bool>> = LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// `None` when the server doesn't watch for them.
pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Settings>, DbErr> {
    let settings = search!(auto_mod_config::Entity => GuildId eq guild_id)
        .into_select()
        .into_partial_model::<Settings>()
        .one(db)
        .await?;
    Ok(settings.filter(|settings| settings.ghost_ping_enabled))
}

/// Whether it does, up to ten seconds late.
pub async fn is_on_lately(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let read = async { Ok::<_, DbErr>(read(db, guild_id).await?.is_some()) };
    Ok(*KNOWN.recent(guild_id, read).await?)
}
