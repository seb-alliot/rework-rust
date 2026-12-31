//! Asking Discord again while it is out of reach: giving up would leave the lock open.
use runique::prelude::{Duration, tokio, tracing};

use base_discord::DiscordError;

/// Between two tries, in seconds.
const PAUSES: [u64; 3] = [1, 5, 20];

/// What `ask` gives, tried again while Discord doesn't answer. A refusal is an answer.
pub async fn insisting<T, F>(ask: impl Fn() -> F) -> Result<T, DiscordError>
where
    F: Future<Output = Result<T, DiscordError>>,
{
    for pause in PAUSES {
        match ask().await {
            Err(DiscordError::Unavailable(why)) => {
                tracing::warn!(why, pause, "verrou d'administration : Discord redemandé");
                tokio::time::sleep(Duration::from_secs(pause)).await;
            }
            answer => return answer,
        }
    }
    ask().await
}
