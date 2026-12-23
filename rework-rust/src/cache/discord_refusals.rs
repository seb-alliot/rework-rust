//! What Discord just refused to the bot, for want of a permission: it isn't
//! asked again each time a page opens. A minute only, so that the permission
//! given meanwhile soon counts.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError},
    time::{Duration, Instant},
};

const KEPT: Duration = Duration::from_secs(60);

/// When each path was refused.
static REFUSED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

pub fn is_known(path: &str) -> bool {
    REFUSED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(path)
        .is_some_and(|refused_at| refused_at.elapsed() < KEPT)
}

pub fn remember(path: String) {
    let mut refused = REFUSED.lock().unwrap_or_else(PoisonError::into_inner);
    refused.retain(|_, refused_at| refused_at.elapsed() < KEPT);
    refused.insert(path, Instant::now());
}
