//! What a channel whose owner left is going through, one stage at the most by channel, in
//! memory only. Without one, the button of the panel claims the channel.
use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU64, Ordering},
};

use runique::prelude::{Duration, HashMap, LazyLock, tokio};
use tokio::sync::oneshot;

use discord_shared::owner;
use guild_temp_voice::open;

use super::{claim_message::ClaimMessage, handover_card::HandoverCard};
use crate::AUTO_THREAD;

#[derive(Clone)]
pub enum Stage {
    /// The owner who left chooses the next one: until then, only the staff may claim.
    Handover {
        owner_id: String,
        /// In milliseconds.
        ends_at: i64,
        /// `None` until it is sent.
        card: Option<HandoverCard>,
    },
    /// The message to claim the channel is posted.
    Waiting(ClaimMessage),
    /// A member claimed it, which the staff may undo for a while.
    Claimed {
        claimant_id: String,
        message: ClaimMessage,
    },
}

struct UnderWay {
    /// Tells this stage from another of the same kind that took its place.
    number: u64,
    stage: Stage,
    /// Dropped with the stage, it stops what was to happen at its end.
    timer: Option<oneshot::Sender<()>>,
}

impl UnderWay {
    fn end(self) -> Stage {
        drop(self.timer);
        self.stage
    }
}

static UNDER_WAY: LazyLock<Mutex<HashMap<String, UnderWay>>> = LazyLock::new(Mutex::default);

fn under_way() -> MutexGuard<'static, HashMap<String, UnderWay>> {
    UNDER_WAY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Begins `stage` in place of the one there was, which is given back beside the number of
/// the new one. `None` for a channel that is closed: nothing would ever forget it.
pub fn start(channel_id: &str, stage: Stage) -> Option<(u64, Option<Stage>)> {
    static NUMBERS: AtomicU64 = AtomicU64::new(0);

    let mut all = under_way();
    if !open::is_open(channel_id) {
        return None;
    }
    let number = NUMBERS.fetch_add(1, Ordering::Relaxed);
    let next = UnderWay {
        number,
        stage,
        timer: None,
    };
    let former = all.insert(channel_id.to_string(), next);
    Some((number, former.map(UnderWay::end)))
}

pub fn read(channel_id: &str) -> Option<Stage> {
    let all = under_way();
    all.get(channel_id).map(|one| one.stage.clone())
}

/// Changes the stage `number`; `false` when it is over.
pub fn change(channel_id: &str, number: u64, change: impl FnOnce(&mut Stage)) -> bool {
    let mut all = under_way();
    let Some(one) = all.get_mut(channel_id).filter(|one| one.number == number) else {
        return false;
    };
    change(&mut one.stage);
    true
}

/// What [`when_over`] waits with; `None` when the stage `number` is over.
pub fn arm(channel_id: &str, number: u64) -> Option<oneshot::Receiver<()>> {
    let mut all = under_way();
    let one = all.get_mut(channel_id).filter(|one| one.number == number)?;
    let (timer, stopped) = oneshot::channel();
    one.timer = Some(timer);
    Some(stopped)
}

pub fn end(channel_id: &str) -> Option<Stage> {
    under_way().remove(channel_id).map(UnderWay::end)
}

/// Ends the stage `number`, and not one that took its place.
pub fn end_if(channel_id: &str, number: u64) -> Option<Stage> {
    let mut all = under_way();
    all.get(channel_id).filter(|one| one.number == number)?;
    all.remove(channel_id).map(UnderWay::end)
}

/// Does `act` once `delay` has passed, unless the stage ends before. It may end at that very
/// moment: `act` looks at it again within the turn of the channel. Nothing is done once
/// the TypeScript bot has the module back.
pub fn when_over(
    delay: Duration,
    stopped: oneshot::Receiver<()>,
    act: impl Future<Output = ()> + Send + 'static,
) {
    tokio::spawn(async move {
        let is_over = tokio::time::timeout(delay, stopped).await.is_err();
        if is_over && owner::has(AUTO_THREAD) {
            act.await;
        }
    });
}

impl Stage {
    /// The channel went to `owner_id` another way: what this stage sent says so.
    pub async fn tell_taken_by(&self, owner_id: &str) {
        match self {
            Self::Handover { card, .. } => {
                if let Some(card) = card {
                    card.tell_taken_by(owner_id).await;
                }
            }
            Self::Waiting(message) | Self::Claimed { message, .. } => {
                message.tell_taken_by(owner_id, false).await;
            }
        }
    }
}
