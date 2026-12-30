//! Waiting for the TypeScript bot, which turns away the accounts a server refuses: without
//! its answer nobody is greeted.
use std::time::Instant;

use runique::prelude::{Duration, tokio};

const PERIOD: Duration = Duration::from_secs(5);
/// Longer than the bot takes to restart. Past it, a welcome would come out of nowhere.
const LONGEST: Duration = Duration::from_secs(600);

/// Asks again until there is an answer; `None` when none came in time.
pub async fn ask_again<T, F>(ask: impl Fn() -> F) -> Option<T>
where
    F: Future<Output = Result<T, String>>,
{
    let started = Instant::now();
    while started.elapsed() < LONGEST {
        tokio::time::sleep(PERIOD).await;
        if let Ok(answer) = ask().await {
            return Some(answer);
        }
    }
    None
}
