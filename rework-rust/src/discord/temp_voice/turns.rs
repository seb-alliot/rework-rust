//! One thing at a time on a channel: two changes at once would each write over what the
//! other did. The other channels don't wait.
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError, Weak},
};

use runique::prelude::tokio;
use tokio::sync::OwnedMutexGuard;

type Turn = tokio::sync::Mutex<()>;

/// What is under way, by name. A name is forgotten once nobody waits.
static TURNS: LazyLock<Mutex<HashMap<String, Weak<Turn>>>> = LazyLock::new(Mutex::default);

/// The turn to change the channel, first come first served, held until it is dropped. Who
/// holds it must not ask for it again: they would wait for themselves.
pub async fn wait_for_channel(channel_id: &str) -> OwnedMutexGuard<()> {
    wait_for(channel_id.to_string()).await
}

/// The turn to find the channels of a server again. Always asked before that of a channel.
pub(crate) async fn wait_for_server(guild_id: &str) -> OwnedMutexGuard<()> {
    wait_for(format!("server:{guild_id}")).await
}

/// The turn to ask the owner of a channel about its members, one message by member.
pub(crate) async fn wait_for_questions(channel_id: &str) -> OwnedMutexGuard<()> {
    wait_for(format!("questions:{channel_id}")).await
}

async fn wait_for(name: String) -> OwnedMutexGuard<()> {
    let turn = {
        let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
        turns.retain(|_, turn| turn.strong_count() > 0);
        match turns.get(&name).and_then(Weak::upgrade) {
            Some(turn) => turn,
            None => {
                let turn = Arc::new(Turn::default());
                turns.insert(name, Arc::downgrade(&turn));
                turn
            }
        }
    };
    turn.lock_owned().await
}
