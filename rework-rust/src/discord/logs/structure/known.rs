//! The channels, the roles and the members as last heard: Discord only tells what they
//! become. A server is described whole when the bot connects; its members are met one by
//! one. What was never heard of is found by `undone`.
use std::{
    collections::hash_map::Entry,
    mem,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::prelude::*;
use twilight_model::guild::Guild;

use super::states::{ChannelState, MemberState, RoleState};
use crate::LOGS;
use base_discord::server_content::server;
use discord_shared::owner;

/// Beyond, all are forgotten. The channels and the roles need no such limit: Discord has
/// its own by server, and a server left is forgotten.
const MOST_MEMBERS: usize = 50_000;

/// What something was before what is heard of it.
pub enum Before<T> {
    Known(T),
    Unknown,
    /// A later event was handled first: its journal told of this change too.
    Told,
}

struct Kept<T> {
    state: T,
    /// The turn of the event it comes from: see `Heard::turn`.
    turn: u64,
}

type States<K, T> = HashMap<K, Kept<T>>;

#[derive(Default)]
struct Server {
    channels: States<u64, ChannelState>,
    roles: States<u64, RoleState>,
}

#[derive(Default)]
struct Memory {
    servers: HashMap<u64, Server>,
    /// By server and member.
    members: States<(u64, u64), MemberState>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

/// Without what the TypeScript bot may have seen change since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(LOGS);
    if memory.taken != taken {
        *memory = Memory {
            taken,
            ..Memory::default()
        };
    }
    memory
}

fn replace<K: Eq + std::hash::Hash, T>(
    states: &mut States<K, T>,
    key: K,
    state: T,
    turn: u64,
) -> Before<T> {
    let kept = Kept { state, turn };
    match states.entry(key) {
        Entry::Vacant(free) => {
            free.insert(kept);
            Before::Unknown
        }
        Entry::Occupied(known) if known.get().turn > turn => Before::Told,
        Entry::Occupied(mut known) => Before::Known(mem::replace(known.get_mut(), kept).state),
    }
}

/// All of a server, as Discord describes it when the bot connects.
pub fn learn(server: &Guild, turn: u64) {
    let guild = server.id.get();
    let mut memory = memory();
    let channels = server.channels.iter().filter_map(|channel| {
        let state = ChannelState::of(channel)?;
        Some((channel.id.get(), Kept { state, turn }))
    });
    let roles = server.roles.iter().map(|role| {
        let state = RoleState::from(role);
        (role.id.get(), Kept { state, turn })
    });
    let mut found = Server {
        channels: channels.collect(),
        roles: roles.collect(),
    };
    if let Some(known) = memory.servers.remove(&guild) {
        // What was heard since is more recent.
        let channels = known.channels.into_iter();
        let channels = channels.filter(|(_, kept)| kept.turn > turn);
        found.channels.extend(channels);
        let roles = known.roles.into_iter();
        let roles = roles.filter(|(_, kept)| kept.turn > turn);
        found.roles.extend(roles);
    }
    memory.servers.insert(guild, found);
    for member in &server.members {
        let key = (guild, member.user.id.get());
        meet(&mut memory, key, MemberState::from(member), turn);
    }
}

pub fn forget_server(guild: u64) {
    let mut memory = memory();
    memory.servers.remove(&guild);
    memory.members.retain(|(server, _), _| *server != guild);
}

pub fn channel(guild: u64, id: u64, state: ChannelState, turn: u64) -> Before<ChannelState> {
    let mut memory = memory();
    let server = memory.servers.entry(guild).or_default();
    replace(&mut server.channels, id, state, turn)
}

pub fn forget_channel(guild: u64, id: u64) {
    if let Some(server) = memory().servers.get_mut(&guild) {
        server.channels.remove(&id);
    }
}

pub fn role(guild: u64, id: u64, state: RoleState, turn: u64) -> Before<RoleState> {
    let mut memory = memory();
    let server = memory.servers.entry(guild).or_default();
    replace(&mut server.roles, id, state, turn)
}

/// Gives what it was. Discord doesn't tell its holders that they lost it.
pub fn forget_role(guild: u64, id: u64) -> Option<RoleState> {
    let mut memory = memory();
    for ((server, _), member) in &mut memory.members {
        if *server == guild {
            member.state.roles.retain(|role| *role != id);
        }
    }
    let kept = memory.servers.get_mut(&guild)?.roles.remove(&id)?;
    Some(kept.state)
}

pub fn member(guild: u64, id: u64, state: MemberState, turn: u64) -> Before<MemberState> {
    meet(&mut memory(), (guild, id), state, turn)
}

fn meet(
    memory: &mut Memory,
    key: (u64, u64),
    state: MemberState,
    turn: u64,
) -> Before<MemberState> {
    let members = &mut memory.members;
    if members.len() >= MOST_MEMBERS && !members.contains_key(&key) {
        members.clear();
    }
    replace(members, key, state, turn)
}

pub fn forget_member(guild: u64, id: u64) {
    memory().members.remove(&(guild, id));
}

/// The names of `roles`, without those of the roles that are gone.
pub async fn role_names(guild: u64, roles: &HashSet<u64>) -> HashMap<u64, String> {
    let mut names: HashMap<u64, String> = {
        let memory = memory();
        let server = memory.servers.get(&guild);
        let name_of = |id: &u64| Some((*id, server?.roles.get(id)?.state.name.clone()));
        roles.iter().filter_map(name_of).collect()
    };
    if names.len() == roles.len() {
        return names;
    }
    match server::server(&guild.to_string()).await {
        Ok(server) => {
            for role in (*server).iter().flat_map(|server| &server.roles) {
                if let Ok(id) = role.id.parse::<u64>()
                    && roles.contains(&id)
                {
                    names.entry(id).or_insert_with(|| role.name.clone());
                }
            }
        }
        Err(error) => tracing::warn!(%error, guild, "noms des rôles illisibles"),
    }
    names
}
