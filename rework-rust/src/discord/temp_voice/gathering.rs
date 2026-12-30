//! Events that come together about the same thing: the first one does the work of all, the
//! others only say what is to be done. Forty members moved at once would otherwise keep
//! forty events waiting for one channel, and hold back those of the other servers.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, LazyLock};

/// What is left to do, by name; a name is there as long as someone is at it.
static LEFT: LazyLock<Mutex<HashMap<String, Vec<String>>>> = LazyLock::new(Mutex::default);

fn left() -> MutexGuard<'static, HashMap<String, Vec<String>>> {
    LEFT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What there is to do, each once, what comes meanwhile included.
pub struct Gathered {
    name: String,
    is_over: bool,
}

/// Adds `item` to what `name` has to do; `None` when someone is at it already.
pub fn add(name: String, item: &str) -> Option<Gathered> {
    let mut left = left();
    if let Some(items) = left.get_mut(&name) {
        if !items.iter().any(|known| known == item) {
            items.push(item.to_string());
        }
        return None;
    }
    left.insert(name.clone(), vec![item.to_string()]);
    Some(Gathered {
        name,
        is_over: false,
    })
}

impl Iterator for Gathered {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        if self.is_over {
            return None;
        }
        let mut left = left();
        if let Some(items) = left.get_mut(&self.name)
            && !items.is_empty()
        {
            return Some(items.remove(0));
        }
        left.remove(&self.name);
        self.is_over = true;
        None
    }
}

impl Drop for Gathered {
    /// Interrupted, it must not keep the next ones from being done.
    fn drop(&mut self) {
        if !self.is_over {
            left().remove(&self.name);
        }
    }
}
