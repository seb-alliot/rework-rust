//! One thing at a time about a member: their goodbye waits for their welcome, and of two
//! clicks at once the second sees what the first gave.
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError, Weak},
};

use runique::prelude::tokio;
use tokio::sync::OwnedMutexGuard;

type Turn = tokio::sync::Mutex<()>;

/// What is under way, by name. A name is forgotten once nobody waits.
static TURNS: LazyLock<Mutex<HashMap<String, Weak<Turn>>>> = LazyLock::new(Mutex::default);

pub async fn wait_for_turn(name: String) -> OwnedMutexGuard<()> {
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
