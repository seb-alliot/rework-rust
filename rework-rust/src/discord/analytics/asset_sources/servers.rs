//! What the servers of the bot own, as Discord tells it when the bot connects and at each
//! change. While the TypeScript bot has the module nothing is heard: what was known before
//! is then asked for again, once a server.
use std::sync::{PoisonError, RwLock};

use runique::prelude::*;
use twilight_model::{
    gateway::{event::Event, payload::incoming::GuildCreate},
    guild::{Emoji, PartialGuild},
};

use crate::ANALYTICS;
use base_discord::{
    requests::recent::{Recent, STALE_TTL},
    server_content::previews,
};
use discord_shared::{module::Heard, owner};

#[derive(Clone)]
pub struct Server {
    pub id: u64,
    pub name: String,
    /// The hash of its picture.
    pub icon: Option<String>,
    emojis: Arc<HashSet<u64>>,
    stickers: Arc<HashSet<u64>>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

impl Server {
    pub fn has_emoji(&self, id: &str) -> bool {
        id.parse::<u64>().is_ok_and(|id| self.emojis.contains(&id))
    }

    pub fn has_sticker(&self, id: &str) -> bool {
        id.parse::<u64>()
            .is_ok_and(|id| self.stickers.contains(&id))
    }
}

static SERVERS: LazyLock<RwLock<HashMap<u64, Server>>> = LazyLock::new(RwLock::default);
/// One question for all those who need the same server.
static ASKED: LazyLock<Recent<Option<Server>>> =
    LazyLock::new(|| Recent::new(STALE_TTL, STALE_TTL));

/// The server if it is one of the bot, as last heard of.
pub fn known(id: u64) -> Option<Server> {
    let servers = SERVERS.read().unwrap_or_else(PoisonError::into_inner);
    servers.get(&id).cloned()
}

/// The server of the bot that owns the emoji.
pub fn owner_of_emoji(id: &str) -> Option<Server> {
    let servers = SERVERS.read().unwrap_or_else(PoisonError::into_inner);
    servers
        .values()
        .find(|server| server.has_emoji(id))
        .cloned()
}

/// What the server owns. `None` when Discord can't tell: its emojis then pass for those of
/// another.
pub async fn read(guild: u64) -> Option<Server> {
    let taken = owner::times_taken(ANALYTICS);
    if let Some(server) = known(guild).filter(|server| server.taken == taken) {
        return Some(server);
    }
    let guild_id = guild.to_string();
    let key = format!("{taken}:{guild_id}");
    let answer = ASKED.get(&key, false, async {
        let preview = previews::read(&guild_id).await?;
        let server = preview.map(|preview| Server {
            id: guild,
            name: preview.name,
            icon: preview.icon,
            emojis: numbers(
                preview
                    .emojis
                    .iter()
                    .filter_map(|emoji| emoji.id.parse::<u64>().ok()),
            ),
            stickers: numbers(
                preview
                    .stickers
                    .iter()
                    .filter_map(|one| one.id.parse::<u64>().ok()),
            ),
            taken,
        });
        if let Some(server) = &server {
            keep(server.clone());
        }
        Ok(server)
    });
    match answer.await {
        Ok(server) => (*server).clone(),
        Err(error) => {
            tracing::warn!(%error, guild_id, "emojis du serveur illisibles, comptés comme venant d'ailleurs");
            None
        }
    }
}

fn numbers(ids: impl Iterator<Item = u64>) -> Arc<HashSet<u64>> {
    Arc::new(ids.collect())
}

fn emojis(emojis: &[Emoji]) -> Arc<HashSet<u64>> {
    numbers(emojis.iter().map(|emoji| emoji.id.get()))
}

fn keep(server: Server) {
    let mut servers = SERVERS.write().unwrap_or_else(PoisonError::into_inner);
    servers.insert(server.id, server);
}

/// Changes what is known of the server; one never read will be when it is needed.
fn change(id: u64, change: impl FnOnce(&mut Server)) {
    let mut servers = SERVERS.write().unwrap_or_else(PoisonError::into_inner);
    if let Some(server) = servers.get_mut(&id) {
        change(server);
    }
}

pub fn on_change(heard: &Heard) {
    match &heard.event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                keep(Server {
                    id: server.id.get(),
                    name: server.name.clone(),
                    icon: server.icon.as_ref().map(ToString::to_string),
                    emojis: emojis(&server.emojis),
                    stickers: numbers(server.stickers.iter().map(|one| one.id.get())),
                    taken: owner::times_taken(ANALYTICS),
                });
            }
        }
        // Still a server of the bot when Discord only can't show it for now.
        Event::GuildDelete(left) if left.unavailable != Some(true) => {
            let mut servers = SERVERS.write().unwrap_or_else(PoisonError::into_inner);
            servers.remove(&left.id.get());
        }
        Event::GuildUpdate(update) => {
            let PartialGuild { id, name, icon, .. } = &update.0;
            change(id.get(), |server| {
                server.name.clone_from(name);
                server.icon = icon.as_ref().map(ToString::to_string);
            });
        }
        Event::GuildEmojisUpdate(update) => {
            let emojis = emojis(&update.emojis);
            change(update.guild_id.get(), |server| server.emojis = emojis);
        }
        Event::GuildStickersUpdate(update) => {
            let stickers = numbers(update.stickers.iter().map(|one| one.id.get()));
            change(update.guild_id.get(), |server| server.stickers = stickers);
        }
        _ => {}
    }
}
