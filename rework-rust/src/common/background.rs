//! Work the answer doesn't wait for.
use std::fmt;

use runique::prelude::{tokio, tracing};

/// Runs `task` aside: the answer doesn't wait for it, nor depend on it.
pub fn run_in_background<T, E: fmt::Display>(
    what: &'static str,
    task: impl Future<Output = Result<T, E>> + Send + 'static,
) {
    tokio::spawn(async move {
        if let Err(error) = task.await {
            tracing::warn!(%error, "{what} : enregistrement impossible");
        }
    });
}
