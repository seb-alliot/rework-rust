//! The connections to Discord, for the bot to say where it wants to be: this can't be
//! asked by the requests.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, LazyLock};
use twilight_gateway::MessageSender;
use twilight_model::{
    gateway::ShardId,
    id::{Id, marker::GuildMarker},
};

/// By number.
type Open = HashMap<u32, (ShardId, MessageSender)>;

static OPEN: LazyLock<Mutex<Open>> = LazyLock::new(Mutex::default);

fn open() -> MutexGuard<'static, Open> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps the way to speak on the connection, for as long as the bot runs.
pub fn reached_by(shard: ShardId, sender: MessageSender) {
    open().insert(shard.number(), (shard, sender));
}

/// The one the server is told of on, as Discord shares them out.
pub(super) fn of_server(guild_id: Id<GuildMarker>) -> Option<MessageSender> {
    let is_of = |shard: ShardId| {
        (guild_id.get() >> 22) % u64::from(shard.total()) == u64::from(shard.number())
    };
    let open = open();
    let (_, sender) = open.values().find(|(shard, _)| is_of(*shard))?;
    Some(sender.clone())
}
