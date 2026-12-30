//! Which servers this bot serves, and which modules each one runs.
use std::{
    sync::{Mutex, PoisonError, RwLock},
    time::Instant,
};

use runique::prelude::*;

use base_bot::presence;
use base_discord::server_content::server;
use base_redis::shared_with_bot::kept_as;
use entities_servers::guild;
use guild_core::features;

const REFRESH_PERIOD: Duration = Duration::from_secs(30);
/// How long the modules of a server are believed without asking Redis again.
const FRESH_FOR: Duration = Duration::from_secs(10);
const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);
/// How long a server is believed left. The bot back in it, what is due waits until then.
const LEFT_FOR: Duration = Duration::from_secs(600);

/// The servers another bot serves: one of their own, or a white label.
static ELSEWHERE: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(RwLock::default);

/// The servers the bot was found out of, and when.
static LEFT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// The modules on, by server.
static RUNNING: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Mutex::default);

struct Known {
    modules: HashSet<String>,
    read_at: Instant,
}

pub fn is_served_here(guild_id: &str) -> bool {
    let elsewhere = ELSEWHERE.read().unwrap_or_else(PoisonError::into_inner);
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
        let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
        left.insert(guild_id.to_string(), Instant::now());
    }
    found.is_ok_and(|server| server.is_some())
}

/// What a server left behind stays due for good: Discord isn't asked every minute.
fn has_left(guild_id: &str) -> bool {
    let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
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
            let mut elsewhere = ELSEWHERE.write().unwrap_or_else(PoisonError::into_inner);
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
    if let Some(is_on) = remembered(guild_id, module) {
        return Ok(is_on);
    }
    let modules = read_running(engine, guild_id).await?;
    let is_on = modules.contains(module);
    let read_at = Instant::now();
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    running.retain(|_, known| known.read_at.elapsed() < FORGOTTEN_AFTER);
    running.insert(guild_id.to_string(), Known { modules, read_at });
    Ok(is_on)
}

/// `None` for who has to read it again; the others go on with what was known.
fn remembered(guild_id: &str, module: &str) -> Option<bool> {
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    let known = running.get_mut(guild_id)?;
    if known.read_at.elapsed() > FRESH_FOR {
        known.read_at = Instant::now();
        return None;
    }
    Some(known.modules.contains(module))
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
