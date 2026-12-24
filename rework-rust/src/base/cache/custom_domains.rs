//! The dashboards served on their server's own domain, as last read: Traefik
//! would drop those missing from an answer, so a database that can't be read
//! must not empty the list. The bot keeps it in its memory too.
use std::sync::{Mutex, PoisonError};

#[derive(Clone)]
pub struct Domain {
    pub host: String,
    /// The port of the instance that serves this server alone.
    pub api_port: Option<i32>,
}

static LAST_READ: Mutex<Vec<Domain>> = Mutex::new(Vec::new());

pub fn remember(domains: &[Domain]) {
    *LAST_READ.lock().unwrap_or_else(PoisonError::into_inner) = domains.to_vec();
}

/// Empty when nothing was read since this server started.
pub fn last_read() -> Vec<Domain> {
    LAST_READ
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}
