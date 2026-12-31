//! Whether a server asks for its messages to be remembered: asked at each message, so kept
//! in memory for ten seconds.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::server_part::ServerPart;
use base_memory::short_memory::ShortMemory;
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

static KNOWN: LazyLock<ShortMemory<bool>> = LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

pub async fn is_on(engine: &AEngine, guild_id: &str) -> Result<bool, DbErr> {
    Ok(*KNOWN.recent(guild_id, read(engine, guild_id)).await?)
}

async fn read(engine: &AEngine, guild_id: &str) -> Result<bool, DbErr> {
    let mut saved = kept_as::<Saved>(engine, &format!("guild:{guild_id}:config")).await;
    if saved.is_none() {
        saved = Saved::of_server(&engine.db, guild_id).await?;
    }
    Ok(saved.is_some_and(|saved| saved.message_cache_enabled))
}

pub fn forget(guild_id: &str) {
    KNOWN.forget(guild_id);
}
