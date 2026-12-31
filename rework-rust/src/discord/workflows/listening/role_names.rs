//! What the roles are called: Discord only gives the number of one that is removed.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, LazyLock};
use twilight_model::guild::Role;

use crate::WORKFLOWS;
use base_discord::server_content::server;
use discord_shared::owner;

#[derive(Default)]
struct Memory {
    /// By server, then by role.
    servers: HashMap<u64, HashMap<u64, String>>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

/// Without the names the TypeScript bot may have seen change since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(WORKFLOWS);
    if memory.taken != taken {
        *memory = Memory {
            taken,
            ..Memory::default()
        };
    }
    memory
}

pub fn learn<'a>(guild: u64, roles: impl IntoIterator<Item = &'a Role>) {
    let named = roles.into_iter();
    let named = named.map(|role| (role.id.get(), role.name.clone()));
    memory().servers.entry(guild).or_default().extend(named);
}

pub fn forget_server(guild: u64) {
    memory().servers.remove(&guild);
}

/// The name of a role just removed. For one never heard of, what was last read of the server
/// may still have it; `None` otherwise.
pub fn take(guild: u64, role: u64) -> Option<String> {
    let known = {
        let mut memory = memory();
        let server = memory.servers.get_mut(&guild);
        server.and_then(|roles| roles.remove(&role))
    };
    known.or_else(|| last_read(guild, role))
}

fn last_read(guild: u64, role: u64) -> Option<String> {
    let server = server::kept_server(&guild.to_string())?;
    let id = role.to_string();
    let mut roles = server.as_ref().as_ref()?.roles.iter();
    Some(roles.find(|role| role.id == id)?.name.clone())
}
