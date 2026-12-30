//! Whose data a server uses. Servers in a network share theirs: what the bot
//! stores for one of them, apart from the tables of `LOCAL_MODELS`
//! (`networkScope.ts`), is stored under the network's main server. A server may still
//! keep some groups of tables for itself: for those, ask with [`data_server_of`].
use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use runique::{prelude::*, sea_orm::EntityName};

use crate::network_groups::group_of;
use entities_support::guild_network_member::{Column, Entity};

/// The role of a network's main server.
const PRIMARY: &str = "PRIMARY";

/// A server joining or leaving a network is noticed after this long, as in the
/// bot.
const KEPT: Duration = Duration::from_secs(30);

/// Beyond that many servers, those read too long ago are forgotten.
const MOST_KEPT: usize = 2000;

/// What a server shares with its network.
#[derive(Clone)]
struct Link {
    /// The main server of the network, or the server itself outside one.
    main: String,
    /// The groups of tables it keeps for itself.
    kept_groups: Vec<String>,
}

impl Link {
    fn alone(guild_id: &str) -> Self {
        Self {
            main: guild_id.to_string(),
            kept_groups: Vec::new(),
        }
    }

    /// The server whose rows `guild_id` uses in the tables of `group`.
    fn server_for(self, guild_id: &str, group: Option<&str>) -> String {
        if group.is_some_and(|group| self.kept_groups.iter().any(|kept| kept == group)) {
            guild_id.to_string()
        } else {
            self.main
        }
    }
}

/// What each server shares, and when that was read.
static KNOWN: LazyLock<Mutex<HashMap<String, (Link, Instant)>>> = LazyLock::new(Mutex::default);

/// The server whose data `guild_id` uses, itself outside a network, in the tables that
/// no server keeps for itself.
pub async fn data_server(db: &ADb, guild_id: &str) -> String {
    link(db, guild_id).await.main
}

/// The server whose rows `guild_id` uses in `table`: a server of a network may keep that
/// table for itself.
pub async fn data_server_of(db: &ADb, guild_id: &str, table: impl EntityName) -> String {
    let group = group_of(table.table_name());
    link(db, guild_id).await.server_for(guild_id, group)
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
    known_link(guild_id).map(|link| link.main)
}

fn known_link(guild_id: &str) -> Option<Link> {
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let (link, read_at) = known.get(guild_id)?;
    (read_at.elapsed() < KEPT).then(|| link.clone())
}

/// For each of the servers `ids`, the one whose data it uses in the tables that no server
/// keeps for itself.
pub async fn data_servers(db: &ADb, ids: &[&str]) -> HashMap<String, String> {
    let links = links(db, ids).await;
    links
        .into_iter()
        .map(|(id, link)| (id, link.main))
        .collect()
}

/// For each of the servers `ids`, the one whose rows it uses in `table`.
pub async fn data_servers_of(
    db: &ADb,
    ids: &[&str],
    table: impl EntityName,
) -> HashMap<String, String> {
    let group = group_of(table.table_name());
    let links = links(db, ids).await.into_iter();
    links
        .map(|(id, link)| {
            let server = link.server_for(&id, group);
            (id, server)
        })
        .collect()
}

async fn link(db: &ADb, guild_id: &str) -> Link {
    if let Some(link) = known_link(guild_id) {
        return link;
    }
    let mut read = links(db, &[guild_id]).await;
    read.remove(guild_id)
        .unwrap_or_else(|| Link::alone(guild_id))
}

/// When the networks can't be read, each server uses its own data, as in the bot.
async fn links(db: &ADb, ids: &[&str]) -> HashMap<String, Link> {
    let mut links: HashMap<String, Link> = ids
        .iter()
        .filter_map(|id| Some(((*id).to_string(), known_link(id)?)))
        .collect();
    let to_read: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !links.contains_key(*id))
        .collect();
    if to_read.is_empty() {
        return links;
    }
    let (mut joined, is_read) = match joined_links(db, &to_read).await {
        Ok(joined) => (joined, true),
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
        let link = joined.remove(id).unwrap_or_else(|| Link::alone(id));
        if is_read {
            known.insert(id.to_string(), (link.clone(), read_at));
        }
        links.insert(id.to_string(), link);
    }
    links
}

/// What each of the servers `ids` shares with the network it joined, without those
/// outside a network nor the main ones.
async fn joined_links(db: &ADb, ids: &[&str]) -> Result<HashMap<String, Link>, DbErr> {
    let joined: Vec<(String, String, Vec<String>)> =
        search!(Entity => GuildId in (ids), Role ne PRIMARY)
            .into_select()
            .select_only()
            .columns([Column::GuildId, Column::NetworkId, Column::LocalGroups])
            .into_tuple()
            .all(db)
            .await?;
    if joined.is_empty() {
        return Ok(HashMap::new());
    }
    let mains: HashMap<String, String> = Entity::find()
        .select_only()
        .columns([Column::NetworkId, Column::GuildId])
        .filter(Column::NetworkId.is_in(joined.iter().map(|(_, network, _)| network.as_str())))
        .filter(Column::Role.eq(PRIMARY))
        .into_tuple::<(String, String)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    Ok(joined
        .into_iter()
        .filter_map(|(id, network, kept_groups)| {
            let main = mains.get(&network)?.clone();
            Some((id, Link { main, kept_groups }))
        })
        .collect())
}
