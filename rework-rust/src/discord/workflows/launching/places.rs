//! The places of the automations, which aren't those of what listens to Discord: a run may
//! last fifteen seconds. Counted from their start, for the bot to wait for them when it
//! stops.
use runique::{
    prelude::{Duration, LazyLock, tokio, tracing},
    tokio::{
        sync::{Semaphore, SemaphorePermit, watch},
        task::JoinHandle,
        time::timeout,
    },
};

/// Runs at the same time, all servers together: the others wait their turn.
const AT_ONCE: usize = 64;
/// As for all the bot finishes when it stops.
const STOP_TIME: Duration = Duration::from_secs(8);

static PLACES: Semaphore = Semaphore::const_new(AT_ONCE);
static UNDER_WAY: LazyLock<watch::Sender<usize>> = LazyLock::new(|| watch::Sender::new(0));

/// Counts as under way as long as it is held, even by a task that breaks.
struct UnderWay;

impl UnderWay {
    fn begin() -> Self {
        UNDER_WAY.send_modify(|count| *count += 1);
        Self
    }
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        UNDER_WAY.send_modify(|count| *count -= 1);
    }
}

/// Waits for a free place, given back once dropped.
pub async fn one() -> Option<SemaphorePermit<'static>> {
    // Never closed.
    PLACES.acquire().await.ok()
}

/// Does `work` in a task of its own, which nobody has to wait for.
pub(crate) fn start<T: Send + 'static>(
    work: impl Future<Output = T> + Send + 'static,
) -> JoinHandle<T> {
    let counted = UnderWay::begin();
    tokio::spawn(async move {
        let _counted = counted;
        work.await
    })
}

pub async fn finish() {
    let mut under_way = UNDER_WAY.subscribe();
    let is_over = timeout(STOP_TIME, under_way.wait_for(|count| *count == 0))
        .await
        .is_ok();
    if !is_over {
        let left = *UNDER_WAY.borrow();
        tracing::warn!(left, "automatisations coupées par l'arrêt");
    }
}
