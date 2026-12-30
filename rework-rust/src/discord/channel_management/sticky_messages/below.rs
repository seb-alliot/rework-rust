//! The messages written below each pinned one. In memory: writing each of them to the
//! database would cost too much, and a restart only makes the count start again.
use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError},
};

use runique::prelude::{HashMap, LazyLock};

use guild_channels::management::pinned::recognised::is_after;

/// The dashboard asks for no more before one is posted again.
const MOST_KEPT: usize = 200;

/// By channel.
static BELOW: LazyLock<Mutex<HashMap<String, VecDeque<String>>>> = LazyLock::new(Mutex::default);

pub fn add(channel_id: &str, message_id: String) {
    let mut below = BELOW.lock().unwrap_or_else(PoisonError::into_inner);
    let below = below.entry(channel_id.to_string()).or_default();
    if below.len() == MOST_KEPT {
        below.pop_front();
    }
    below.push_back(message_id);
}

/// Nothing is pinned there any more: pinning again starts from nothing.
pub fn forget(channel_id: &str) {
    let mut below = BELOW.lock().unwrap_or_else(PoisonError::into_inner);
    below.remove(channel_id);
}

/// How many were written after `shown`, the message pinned now, whoever posted it.
pub fn count(channel_id: &str, shown: Option<&str>) -> usize {
    let mut below = BELOW.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(below) = below.get_mut(channel_id) else {
        return 0;
    };
    if let Some(shown) = shown {
        below.retain(|message_id| is_after(message_id, shown));
    }
    below.len()
}
