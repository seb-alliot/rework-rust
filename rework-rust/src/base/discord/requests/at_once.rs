//! Several things asked for together, but not all of them.
use runique::{prelude::*, tokio::task::JoinSet};

/// What each piece of `work` gives, `most` at a time, in the order they end.
/// Discord slows down who asks for everything together.
pub async fn a_few_at_once<F>(most: usize, work: Vec<F>) -> Vec<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let mut waiting = work.into_iter();
    let mut running = JoinSet::new();
    let mut done = Vec::new();
    for one in waiting.by_ref().take(most) {
        running.spawn(one);
    }
    while let Some(ended) = running.join_next().await {
        match ended {
            Ok(given) => done.push(given),
            Err(error) => tracing::error!(%error, "demande à Discord interrompue"),
        }
        if let Some(next) = waiting.next() {
            running.spawn(next);
        }
    }
    done
}
