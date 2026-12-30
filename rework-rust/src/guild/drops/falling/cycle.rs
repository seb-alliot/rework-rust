//! What happens to the drops every minute.
use runique::prelude::*;

use super::{closing, planning, removing, settling};

/// Publishes the drops due, closes those whose time has passed, removes the old messages
/// and pays what is late, on the servers `is_ours`. One step that fails doesn't hold back
/// the next ones.
pub async fn run_cycle(engine: &AEngine, is_ours: fn(&str) -> bool) {
    if let Err(error) = planning::publish_due(engine, is_ours).await {
        tracing::error!(%error, "drops à publier illisibles");
    }
    if let Err(error) = closing::close_expired(engine, is_ours).await {
        tracing::error!(%error, "drops expirés illisibles");
    }
    if let Err(error) = removing::remove_messages(&engine.db, is_ours).await {
        tracing::error!(%error, "messages des drops terminés non supprimés");
    }
    if let Err(error) = settling::pay_late(engine, is_ours).await {
        tracing::error!(%error, "versements des drops non repris");
    }
}
