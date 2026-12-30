//! The votes come in bursts: those of a message are counted once for all that come within a
//! few seconds, and never twice at the same time.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use runique::{
    prelude::{AEngine, Duration, tokio, tracing},
    tokio::sync::Semaphore,
};

use guild_starboard::recount::recount;

/// Between a vote and its count.
const WAIT: Duration = Duration::from_secs(4);

/// Counted at the same time: more would take every connection to the database.
static PLACES: Semaphore = Semaphore::const_new(8);

enum Step {
    /// What comes now will be counted.
    Waiting,
    /// What comes now may be missed, so it is counted again after: `is_late`.
    Counting { is_late: bool },
}

/// By message.
static UNDER_WAY: LazyLock<Mutex<HashMap<String, Step>>> = LazyLock::new(Mutex::default);

fn under_way() -> MutexGuard<'static, HashMap<String, Step>> {
    UNDER_WAY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Counts the votes of the message in a moment, without waiting for it.
pub fn count_soon(engine: &AEngine, guild_id: &str, channel_id: String, message_id: String) {
    let mut steps = under_way();
    match steps.get_mut(&message_id) {
        Some(Step::Waiting) => return,
        Some(Step::Counting { is_late }) => {
            *is_late = true;
            return;
        }
        None => {}
    }
    steps.insert(message_id.clone(), Step::Waiting);
    drop(steps);

    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(WAIT).await;
            // Never closed: there is always a place in the end.
            let place = PLACES.acquire().await;
            let counting = Step::Counting { is_late: false };
            under_way().insert(message_id.clone(), counting);
            if let Err(error) = recount(&engine, &guild_id, &channel_id, &message_id).await {
                tracing::error!(%error, guild_id, message_id, "votes non recomptés");
            }
            drop(place);
            if is_done(&message_id) {
                return;
            }
        }
    });
}

/// Whether nothing came during the count; otherwise the message waits again.
fn is_done(message_id: &str) -> bool {
    let mut steps = under_way();
    if let Some(step) = steps.get_mut(message_id)
        && matches!(step, Step::Counting { is_late: true })
    {
        *step = Step::Waiting;
        return false;
    }
    steps.remove(message_id);
    true
}
