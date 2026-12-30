//! Those in memory. The lock is only held here: whoever reads a channel gets a copy.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, LazyLock};

use super::TempChannel;

static OPEN: LazyLock<Mutex<HashMap<String, TempChannel>>> = LazyLock::new(Mutex::default);

fn all() -> MutexGuard<'static, HashMap<String, TempChannel>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// From when it opens, or when the bot finds it again.
pub fn keep(channel_id: &str, channel: TempChannel) {
    all().insert(channel_id.to_string(), channel);
}

pub fn read(channel_id: &str) -> Option<TempChannel> {
    all().get(channel_id).cloned()
}

pub fn is_open(channel_id: &str) -> bool {
    all().contains_key(channel_id)
}

/// Changes a channel at once, and gives what `change` answers; `None` when it is gone.
pub fn change<T>(channel_id: &str, change: impl FnOnce(&mut TempChannel) -> T) -> Option<T> {
    all().get_mut(channel_id).map(change)
}

/// The channels open in a server.
pub fn ids_of(guild_id: &str) -> Vec<String> {
    let all = all();
    let of_server = all.iter().filter(|(_, one)| one.guild_id == guild_id);
    of_server.map(|(id, _)| id.clone()).collect()
}

/// With all that was remembered of it. The caller removes its row too.
pub fn forget(channel_id: &str) {
    all().remove(channel_id);
}
