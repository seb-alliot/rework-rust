//! Whether a server watches for the mentions removed, and what it does then.
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use entities_protection::auto_mod_config;

/// How long it is believed without reading it again: this is asked at every mention.
const FRESH_FOR: Duration = Duration::from_secs(10);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

#[derive(DerivePartialModel)]
#[sea_orm(entity = "auto_mod_config::Entity")]
pub struct Settings {
    ghost_ping_enabled: bool,
    /// `ALERT`, or `WARN` for a warn besides.
    pub ghost_ping_action: String,
    pub bypass_roles: Option<Vec<String>>,
    pub bypass_channels: Option<Vec<String>>,
}

struct Known {
    is_on: bool,
    read_at: Instant,
}

/// By server.
static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Mutex::default);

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
    if let Some(is_on) = remembered(guild_id) {
        return Ok(is_on);
    }
    let is_on = read(db, guild_id).await?.is_some();
    let read_at = Instant::now();
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
    known.insert(guild_id.to_string(), Known { is_on, read_at });
    Ok(is_on)
}

/// `None` for who has to read it again; the others go on with what was known.
fn remembered(guild_id: &str) -> Option<bool> {
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_mut(guild_id)?;
    if known.read_at.elapsed() > FRESH_FOR {
        known.read_at = Instant::now();
        return None;
    }
    Some(known.is_on)
}
