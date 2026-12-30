//! Waiting a moment for Discord, which holds back a third new name in ten minutes without
//! saying it: the change then comes later, and nobody waits for it.
use runique::prelude::{Duration, tokio, tracing};

const LONGEST: Duration = Duration::from_millis(2_500);

pub enum Waited<E> {
    Done,
    Refused(E),
    /// Still on its way.
    Pending,
}

/// `change` goes on even when it is no longer waited for: it logs its own refusal.
pub async fn briefly<E: Send + 'static>(
    change: impl Future<Output = Result<(), E>> + Send + 'static,
) -> Waited<E> {
    match tokio::time::timeout(LONGEST, tokio::spawn(change)).await {
        Ok(Ok(Ok(()))) => Waited::Done,
        Ok(Ok(Err(refusal))) => Waited::Refused(refusal),
        Ok(Err(error)) => {
            tracing::error!(%error, "changement de salon interrompu");
            Waited::Pending
        }
        Err(_) => Waited::Pending,
    }
}
