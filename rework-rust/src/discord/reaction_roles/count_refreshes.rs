//! The numbers on the buttons follow a change of role a few seconds late: all the changes
//! of a server that come meanwhile are written at once.
use std::{
    collections::{HashMap, HashSet},
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use runique::prelude::{AEngine, Duration, tokio, tracing};

use guild_reaction_roles::counts::recount;

/// Between a change and the numbers. The changes that follow don't put it off.
const WAIT: Duration = Duration::from_secs(5);

type Menus = HashSet<String>;

/// The menus to write again, by server; a server is there as long as its task runs.
static WAITING: LazyLock<Mutex<HashMap<String, Menus>>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, HashMap<String, Menus>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes the numbers of the menus in a moment, without waiting for it. Never twice at the
/// same time for a server: Discord seldom gives the numbers, and gives them all at once.
pub fn refresh_soon(engine: &AEngine, guild_id: &str, menu_ids: Vec<String>) {
    if menu_ids.is_empty() {
        return;
    }
    let mut waiting = waiting();
    if let Some(menus) = waiting.get_mut(guild_id) {
        menus.extend(menu_ids);
        return;
    }
    waiting.insert(guild_id.to_string(), menu_ids.into_iter().collect());
    drop(waiting);

    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(WAIT).await;
            let Some(menu_ids) = take(&guild_id) else {
                return;
            };
            if let Err(error) = recount(&engine, &guild_id, menu_ids).await {
                tracing::error!(%error, guild_id, "nombres des menus de rôles non mis à jour");
            }
        }
    });
}

/// The menus to write now; `None` when nothing came since the last time, and the server is
/// then forgotten.
fn take(guild_id: &str) -> Option<Vec<String>> {
    let mut waiting = waiting();
    let menus: Vec<String> = waiting.get_mut(guild_id)?.drain().collect();
    if menus.is_empty() {
        waiting.remove(guild_id);
        return None;
    }
    Some(menus)
}
