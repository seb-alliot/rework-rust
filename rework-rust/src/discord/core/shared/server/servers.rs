//! Which servers this bot serves, and which modules each one runs.
use std::{
    sync::{Mutex, RwLock},
    time::Instant,
};

use runique::prelude::*;

use base_bot::presence;
use base_discord::server_content::server;
use base_locks::{LockAnyway, ReadAnyway};
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::kept_as;
use entities_servers::guild;
use entities_team::staff_server_link as link;
use guild_core::features;

const REFRESH_PERIOD: Duration = Duration::from_secs(30);
/// How long the modules of a server are believed without asking Redis again.
const FRESH_FOR: Duration = Duration::from_secs(10);
/// How long a server is believed left. The bot back in it, what is due waits until then.
const LEFT_FOR: Duration = Duration::from_secs(600);

/// The servers another bot serves: one of their own, or a white label.
static ELSEWHERE: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(RwLock::default);

/// The servers the bot was found out of, and when.
static LEFT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// The modules on, by server.
static RUNNING: LazyLock<ShortMemory<HashSet<String>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

pub fn is_served_here(guild_id: &str) -> bool {
    let elsewhere = ELSEWHERE.read_anyway();
    !elsewhere.contains(guild_id)
}

/// [`is_served_here`], for a server the bot may have left since. Discord out of reach, it
/// isn't said to be there: what is due waits.
pub async fn is_still_served(guild_id: &str) -> bool {
    if !is_served_here(guild_id) {
        return false;
    }
    if has_left(guild_id) {
        return false;
    }
    let found = server::server(guild_id).await;
    if found.as_ref().is_ok_and(|server| server.is_none()) {
        let mut left = LEFT.lock_anyway();
        left.insert(guild_id.to_string(), Instant::now());
    }
    found.is_ok_and(|server| server.is_some())
}

/// What a server left behind stays due for good: Discord isn't asked every minute.
fn has_left(guild_id: &str) -> bool {
    let mut left = LEFT.lock_anyway();
    left.retain(|_, seen_at| seen_at.elapsed() < LEFT_FOR);
    left.contains_key(guild_id)
}

/// Reads who serves what now, then every thirty seconds. What can't be read stays as it
/// was.
pub async fn keep_read(db: ADb) {
    refresh(&db).await;
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(REFRESH_PERIOD).await;
            // Events and tasks only look at what is known: nobody else asks for them.
            presence::refresh().await;
            refresh(&db).await;
        }
    });
}

async fn refresh(db: &ADb) {
    let elsewhere = guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .filter(guild::Column::InstanceId.is_not_null())
        .into_tuple::<String>()
        .all(db)
        .await;
    match elsewhere {
        Ok(ids) => {
            let mut elsewhere = ELSEWHERE.write_anyway();
            *elsewhere = ids.into_iter().collect();
        }
        Err(error) => tracing::warn!(%error, "serveurs des autres bots non relus"),
    }
}

/// Whether the server runs the module, as the TypeScript bot keeps it in Redis, else as
/// the database says.
pub async fn runs(engine: &AEngine, guild_id: &str, module: &str) -> Result<bool, DbErr> {
    Ok(read_running(engine, guild_id).await?.contains(module))
}

/// The same, up to ten seconds late: for what happens at every message.
pub async fn ran_lately(engine: &AEngine, guild_id: &str, module: &str) -> Result<bool, DbErr> {
    let running = RUNNING.recent(guild_id, read_running(engine, guild_id));
    Ok(running.await?.contains(module))
}

/// The server whose team the commands typed on `guild_id` are about: the community's when
/// this one is its staff's, else itself.
// Bot: teamGuild.ts, `resolveTeamGuildId`.
pub async fn team_server(engine: &AEngine, guild_id: &str) -> Result<String, DbErr> {
    const STAFF_SERVER: &str = "staff_server";

    let community: Option<String> = search!(link::Entity =>
        StaffGuildId eq guild_id, Enabled eq true)
    .into_select()
    .select_only()
    .column(link::Column::MainGuildId)
    .into_tuple()
    .one(&engine.db)
    .await?;
    let Some(community) = community else {
        return Ok(guild_id.to_string());
    };
    let is_led = runs(engine, &community, STAFF_SERVER).await? && is_still_served(&community).await;
    Ok(if is_led {
        community
    } else {
        guild_id.to_string()
    })
}

async fn read_running(engine: &AEngine, guild_id: &str) -> Result<HashSet<String>, DbErr> {
    /// What the TypeScript bot keeps, beside the time it read it.
    #[derive(Deserialize)]
    struct Kept {
        v: HashMap<String, bool>,
    }

    let key = format!("guild:{guild_id}:module_states");
    if let Some(kept) = kept_as::<Kept>(engine, &key).await {
        return Ok(on(kept.v));
    }
    let server = features::of_server_named(&engine.db, guild_id).await?;
    Ok(server.map_or_else(HashSet::new, |(_, _, states)| on(states)))
}

fn on<K: Into<String>>(states: HashMap<K, bool>) -> HashSet<String> {
    let on = states.into_iter().filter(|(_, is_on)| *is_on);
    on.map(|(module, _)| module.into()).collect()
}
