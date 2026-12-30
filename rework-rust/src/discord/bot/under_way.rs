//! What the bot is doing: each thing in a task of its own, all waited for at the stop.
use runique::{
    prelude::{Duration, tracing},
    tokio::{task::JoinSet, time::timeout},
};

/// For what is under way, then for Discord to close the connection.
pub const STOP_TIME: Duration = Duration::from_secs(8);

/// Forgets what ended, and tells what broke.
pub fn forget_ended(under_way: &mut JoinSet<()>) {
    while let Some(ended) = under_way.try_join_next() {
        if let Err(error) = ended {
            tracing::error!(%error, "traitement interrompu");
        }
    }
}

/// Lets it all end, for a while; what doesn't is cut.
pub async fn finish(under_way: &mut JoinSet<()>, what: &str) {
    let ending = async { while under_way.join_next().await.is_some() {} };
    if timeout(STOP_TIME, ending).await.is_err() {
        tracing::warn!(
            what,
            left = under_way.len(),
            "traitements coupés par l'arrêt"
        );
    }
}
