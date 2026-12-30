//! What a server chose for its lock.
use std::sync::{Mutex, PoisonError};

use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use entities_protection::auto_mod_config;

#[derive(Clone, DerivePartialModel)]
#[sea_orm(entity = "auto_mod_config::Entity")]
pub struct Settings {
    pub admin_lock_enabled: bool,
    admin_lock_security_role_ids: Option<Vec<String>>,
    pub admin_lock_notify_channel_id: Option<String>,
    pub burst_suspend_enabled: bool,
    pub burst_suspend_fast_limit: i32,
    pub burst_suspend_fast_window_sec: i32,
    pub burst_suspend_slow_limit: i32,
    pub burst_suspend_slow_window_sec: i32,
}

impl Settings {
    /// The roles whose members the lock lets do.
    pub fn trusted_roles(&self) -> &[String] {
        self.admin_lock_security_role_ids.as_deref().unwrap_or(&[])
    }
}

/// The last read, by server that watches something: the database out of reach doesn't
/// open the lock.
static LAST_READ: LazyLock<Mutex<HashMap<String, Settings>>> = LazyLock::new(Mutex::default);

/// `None` when the server watches nothing.
pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Settings>, DbErr> {
    let read = search!(auto_mod_config::Entity => GuildId eq guild_id)
        .into_select()
        .into_partial_model::<Settings>()
        .one(db)
        .await;
    let mut known = LAST_READ.lock().unwrap_or_else(PoisonError::into_inner);
    let settings = match read {
        Ok(settings) => settings,
        Err(error) => {
            let last = known.get(guild_id).cloned();
            return match last {
                Some(last) => {
                    tracing::error!(%error, guild_id, "verrou relu de mémoire");
                    Ok(Some(last))
                }
                None => Err(error),
            };
        }
    };
    let settings =
        settings.filter(|settings| settings.admin_lock_enabled || settings.burst_suspend_enabled);
    match &settings {
        Some(settings) => known.insert(guild_id.to_string(), settings.clone()),
        None => known.remove(guild_id),
    };
    Ok(settings)
}
