//! Whose turn it is to lay a server out. Each makes some twenty requests to Discord,
//! which all share the pace of the bot: too many at once and none would end in time.
use runique::prelude::*;
use tokio::sync::{Semaphore, SemaphorePermit};

/// All servers together.
static PLACES: Semaphore = Semaphore::const_new(3);
/// Those who wait each keep a request open.
static QUEUE: Semaphore = Semaphore::const_new(25);
const PATIENCE: Duration = Duration::from_secs(60);

/// Waits for a place, in the order of arrival; it is given back when dropped. `None`
/// when too many wait already, or after a minute.
pub async fn wait() -> Option<SemaphorePermit<'static>> {
    if let Ok(place) = PLACES.try_acquire() {
        return Some(place);
    }
    let _waiting = QUEUE.try_acquire().ok()?;
    let place = tokio::time::timeout(PATIENCE, PLACES.acquire()).await;
    place.ok()?.ok()
}
