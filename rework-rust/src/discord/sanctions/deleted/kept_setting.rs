//! Whether a server asks for its messages to be remembered: asked at each message, so kept
//! in memory for ten seconds.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use base_redis::shared_with_bot::kept_as;
use entities_servers::guild;

const FRESH_FOR: Duration = Duration::from_secs(10);

/// As the TypeScript bot keeps it, with the whole row.
#[derive(Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
struct Saved {
    message_cache_enabled: bool,
}

/// By server, with when it was read.
static KNOWN: LazyLock<Mutex<HashMap<String, (bool, Instant)>>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, HashMap<String, (bool, Instant)>> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub async fn is_on(engine: &AEngine, guild_id: &str) -> Result<bool, DbErr> {
    let remembered = known().get(guild_id).copied();
    if let Some((is_on, read_at)) = remembered
        && read_at.elapsed() < FRESH_FOR
    {
        return Ok(is_on);
    }
    let read_at = Instant::now();
    let is_on = read(engine, guild_id).await?;
    let mut known = known();
    known.retain(|_, (_, read_at)| read_at.elapsed() < FRESH_FOR);
    known.insert(guild_id.to_string(), (is_on, read_at));
    Ok(is_on)
}

async fn read(engine: &AEngine, guild_id: &str) -> Result<bool, DbErr> {
    let mut saved = kept_as::<Saved>(engine, &format!("guild:{guild_id}:config")).await;
    if saved.is_none() {
        saved = guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(&engine.db)
            .await?;
    }
    Ok(saved.is_some_and(|saved| saved.message_cache_enabled))
}

pub fn forget(guild_id: &str) {
    known().remove(guild_id);
}
