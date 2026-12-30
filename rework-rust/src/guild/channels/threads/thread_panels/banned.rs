//! Who is banned from the threads of a server: anybody may come back in a public one. Only
//! this small list is read at each message (`getThreadBans`).
use runique::prelude::*;

use crate::remembered::{Recalled, Remembered};
use base_redis::shared_with_bot::{forget_key, keep, kept_as};
use entities_channels::panel_thread::{Column, Entity};

/// How long Redis keeps it, in seconds, when nobody says it changed.
const KEPT_FOR: u64 = 300;

/// The members, by thread.
pub type Banned = HashMap<String, Vec<String>>;

static KNOWN: LazyLock<Remembered<Banned>> = LazyLock::new(Remembered::new);

/// As the TypeScript bot keeps it too, under the same name.
fn key_of(guild_id: &str) -> String {
    format!("guild:{guild_id}:tpanel:bans")
}

/// Up to five seconds late, closed threads included: a message brings them back.
pub async fn on_server(engine: &AEngine, guild_id: &str) -> Result<Arc<Banned>, DbErr> {
    if let Recalled::Fresh(known) = KNOWN.recall(guild_id) {
        return Ok(known);
    }
    let known = Arc::new(read(engine, guild_id).await?);
    KNOWN.keep(guild_id, &known);
    Ok(known)
}

async fn read(engine: &AEngine, guild_id: &str) -> Result<Banned, DbErr> {
    let key = key_of(guild_id);
    if let Some(kept) = kept_as(engine, &key).await {
        return Ok(kept);
    }
    let rows: Vec<(String, Vec<String>)> = search!(Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .columns([Column::ThreadId, Column::BannedIds])
        // A list never written isn't different from an empty one: left out too.
        .filter(Column::BannedIds.ne(Vec::<String>::new()))
        .into_tuple()
        .all(&engine.db)
        .await?;
    let banned: Banned = rows.into_iter().collect();
    keep(engine, &key, &banned, KEPT_FOR).await;
    Ok(banned)
}

/// To call once a list of the server changed.
pub async fn forget(engine: &AEngine, guild_id: &str) {
    KNOWN.forget(guild_id);
    forget_key(engine, &key_of(guild_id)).await;
}
