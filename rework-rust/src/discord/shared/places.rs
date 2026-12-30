//! Which channel what happens in a thread counts for: the one it was opened in. Discord
//! tells the channels when the bot connects and at each change; it is only asked for one
//! never heard of.
use std::sync::{PoisonError, RwLock};

use runique::prelude::*;
use twilight_model::{
    channel::{Channel, ChannelType},
    gateway::{event::Event, payload::incoming::GuildCreate},
};

use super::module::Heard;
use base_discord::{
    requests::recent::{Recent, STALE_TTL},
    server_content::channels,
};

/// Past it, they are all forgotten, and learnt again.
const MOST_KEPT: usize = 500_000;

/// By channel, the one it counts for: itself, but for a thread. This never changes.
static KNOWN: LazyLock<RwLock<HashMap<u64, u64>>> = LazyLock::new(RwLock::default);
static ASKED: LazyLock<Recent<u64>> = LazyLock::new(|| Recent::new(STALE_TTL, STALE_TTL));

fn learn(places: impl Iterator<Item = (u64, u64)>) {
    let mut known = KNOWN.write().unwrap_or_else(PoisonError::into_inner);
    if known.len() >= MOST_KEPT {
        known.clear();
    }
    known.extend(places);
}

fn known(channel: u64) -> Option<u64> {
    let known = KNOWN.read().unwrap_or_else(PoisonError::into_inner);
    known.get(&channel).copied()
}

/// `kind` is what Discord says of the channel with a message, when it does.
pub async fn counted_in(channel: u64, kind: Option<ChannelType>) -> u64 {
    if let Some(place) = known(channel) {
        return place;
    }
    if kind.is_some_and(|kind| !kind.is_thread()) {
        learn(std::iter::once((channel, channel)));
        return channel;
    }
    let id = channel.to_string();
    let asked = ASKED.get(&id, false, async {
        let found = channels::read(&id).await?;
        let thread = found.filter(|found| found.is_thread());
        let parent = thread.and_then(|thread| thread.parent_id?.parse::<u64>().ok());
        let place = parent.unwrap_or(channel);
        learn(std::iter::once((channel, place)));
        Ok(place)
    });
    match asked.await {
        Ok(place) => *place,
        Err(error) => {
            tracing::warn!(%error, channel, "salon illisible, compté pour lui-même");
            channel
        }
    }
}

fn place_of(channel: &Channel) -> (u64, u64) {
    let id = channel.id.get();
    let parent = channel.parent_id.filter(|_| channel.kind.is_thread());
    (id, parent.map_or(id, |parent| parent.get()))
}

pub fn on_change(heard: &Heard) {
    match &heard.event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                learn(server.channels.iter().chain(&server.threads).map(place_of));
            }
        }
        Event::ChannelCreate(created) => learn(std::iter::once(place_of(&created.0))),
        Event::ThreadCreate(created) => learn(std::iter::once(place_of(&created.0))),
        Event::ThreadListSync(found) => learn(found.threads.iter().map(place_of)),
        _ => {}
    }
}
