//! Whose data a server uses. Servers in a network share theirs: what the bot
//! stores for one of them, apart from the tables of `LOCAL_MODELS`
//! (`networkScope.ts`), is stored under the network's main server.
use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use runique::{prelude::*, utils::aliases::ADb};

use entities_support::guild_network_member::{Column, Entity};

/// The role of a network's main server.
const PRIMARY: &str = "PRIMARY";

/// A server joining or leaving a network is noticed after this long, as in the
/// bot.
const KEPT: Duration = Duration::from_secs(30);

/// Beyond that many servers, those read too long ago are forgotten.
const MOST_KEPT: usize = 2000;

/// For each server, the one whose data it uses and when that was read.
static KNOWN: LazyLock<Mutex<HashMap<String, (String, Instant)>>> = LazyLock::new(Mutex::default);

/// The server whose data `guild_id` uses: itself outside a network.
pub async fn data_server(db: &ADb, guild_id: &str) -> String {
    if let Some(server) = known_server(guild_id) {
        return server;
    }
    data_servers(db, &[guild_id])
        .await
        .remove(guild_id)
        .unwrap_or_else(|| guild_id.to_string())
}

/// Forgets whose data `guild_id` uses: it just left or joined a network.
pub fn forget_data_server(guild_id: &str) {
    KNOWN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(guild_id);
}

/// What is still believed of `guild_id`, without a table for a single server.
/// `None` when it must be read.
pub fn known_server(guild_id: &str) -> Option<String> {
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let (server, read_at) = known.get(guild_id)?;
    (read_at.elapsed() < KEPT).then(|| server.clone())
}

/// For each of the servers `ids`, the one whose data it uses. When the networks
/// can't be read, each server uses its own, as in the bot.
pub async fn data_servers(db: &ADb, ids: &[&str]) -> HashMap<String, String> {
    let mut servers: HashMap<String, String> = {
        let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        ids.iter()
            .filter_map(|id| {
                let (server, read_at) = known.get(*id)?;
                (read_at.elapsed() < KEPT).then(|| ((*id).to_string(), server.clone()))
            })
            .collect()
    };
    let to_read: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !servers.contains_key(*id))
        .collect();
    if to_read.is_empty() {
        return servers;
    }
    let (mut mains, is_read) = match main_servers(db, &to_read).await {
        Ok(mains) => (mains, true),
        Err(error) => {
            tracing::warn!(%error, "réseaux de serveurs illisibles");
            (HashMap::new(), false)
        }
    };
    let read_at = Instant::now();
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    // What is no longer believed isn't kept either.
    if known.len() >= MOST_KEPT {
        known.retain(|_, (_, read_at)| read_at.elapsed() < KEPT);
    }
    for id in to_read {
        let server = mains.remove(id).unwrap_or_else(|| id.to_string());
        if is_read {
            known.insert(id.to_string(), (server.clone(), read_at));
        }
        servers.insert(id.to_string(), server);
    }
    servers
}

/// The main server of the network each of the servers `ids` joined, without
/// those outside a network nor the main ones.
async fn main_servers(db: &ADb, ids: &[&str]) -> Result<HashMap<String, String>, DbErr> {
    let joined: Vec<(String, String)> = Entity::find()
        .select_only()
        .columns([Column::GuildId, Column::NetworkId])
        .filter(Column::GuildId.is_in(ids.iter().copied()))
        .filter(Column::Role.ne(PRIMARY))
        .into_tuple()
        .all(db)
        .await?;
    if joined.is_empty() {
        return Ok(HashMap::new());
    }
    let mains: HashMap<String, String> = Entity::find()
        .select_only()
        .columns([Column::NetworkId, Column::GuildId])
        .filter(Column::NetworkId.is_in(joined.iter().map(|(_, network)| network.as_str())))
        .filter(Column::Role.eq(PRIMARY))
        .into_tuple::<(String, String)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    Ok(joined
        .into_iter()
        .filter_map(|(id, network)| Some((id, mains.get(&network)?.clone())))
        .collect())
}
