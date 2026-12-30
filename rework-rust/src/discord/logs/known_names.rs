//! The names of the servers and of their channels, which each line of the journals keeps.
//! Discord tells them when the bot connects and at each change; it is only asked for those
//! never heard of.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::*;
use twilight_model::{
    channel::{Channel, ChannelType},
    gateway::{event::Event, payload::incoming::GuildCreate},
};

use crate::LOGS;
use base_discord::server_content::server;
use discord_shared::{module::Heard, owner};

/// Past it, they are all forgotten, and learnt again.
const MOST_CHANNELS: usize = 500_000;

#[derive(Clone)]
pub struct KnownChannel {
    pub name: String,
    pub kind: ChannelType,
}

#[derive(Default)]
struct Names {
    servers: HashMap<u64, String>,
    channels: HashMap<u64, KnownChannel>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

impl Names {
    fn learn(&mut self, channels: impl Iterator<Item = (u64, KnownChannel)>) {
        if self.channels.len() >= MOST_CHANNELS {
            self.channels.clear();
        }
        self.channels.extend(channels);
    }
}

static NAMES: LazyLock<Mutex<Names>> = LazyLock::new(Mutex::default);

/// Without the names the TypeScript bot may have seen change since.
fn names() -> MutexGuard<'static, Names> {
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let taken = owner::times_taken(LOGS);
    if names.taken != taken {
        *names = Names {
            taken,
            ..Names::default()
        };
    }
    names
}

pub async fn of_server(guild: u64) -> String {
    let known = |names: &Names| names.servers.get(&guild).cloned();
    match find(guild, known).await {
        Some(name) => name,
        None => format!("Serveur {guild}"),
    }
}

/// `None` for a channel Discord doesn't show the bot any more.
pub async fn of_channel(guild: u64, channel: u64) -> Option<KnownChannel> {
    find(guild, |names| names.channels.get(&channel).cloned()).await
}

async fn find<T>(guild: u64, known: impl Fn(&Names) -> Option<T>) -> Option<T> {
    let found = known(&names());
    if found.is_some() {
        return found;
    }
    ask(guild).await;
    known(&names())
}

/// What Discord answers is kept a few seconds: a name it doesn't have costs little.
async fn ask(guild: u64) {
    let found = match server::server(&guild.to_string()).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, guild, "noms du serveur illisibles");
            return;
        }
    };
    let Some(server) = &*found else {
        return;
    };
    let mut names = names();
    names.servers.insert(guild, server.name.clone());
    names.learn(server.channels.iter().filter_map(|channel| {
        let known = KnownChannel {
            name: channel.name.clone(),
            kind: channel.kind.into(),
        };
        Some((channel.id.parse().ok()?, known))
    }));
}

fn named(channel: &Channel) -> Option<(u64, KnownChannel)> {
    let known = KnownChannel {
        name: channel.name.clone()?,
        kind: channel.kind,
    };
    Some((channel.id.get(), known))
}

pub fn on_change(heard: &Heard) {
    match &heard.event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                let mut names = names();
                names.servers.insert(server.id.get(), server.name.clone());
                names.learn(
                    server
                        .channels
                        .iter()
                        .chain(&server.threads)
                        .filter_map(named),
                );
            }
        }
        Event::GuildUpdate(server) => {
            let name = server.name.clone();
            names().servers.insert(server.id.get(), name);
        }
        Event::ChannelCreate(channel) => names().learn(named(channel).into_iter()),
        Event::ChannelUpdate(channel) => names().learn(named(channel).into_iter()),
        Event::ThreadCreate(thread) => names().learn(named(thread).into_iter()),
        Event::ThreadUpdate(thread) => names().learn(named(thread).into_iter()),
        Event::ThreadListSync(found) => names().learn(found.threads.iter().filter_map(named)),
        _ => {}
    }
}
