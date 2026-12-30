//! The private message each member acts from in a channel: a single one, removed when
//! another opens. Written over, it might be one they dismissed: Discord doesn't say it, and
//! they would see nothing.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::{Duration, HashMap, LazyLock, tracing};

use discord_shared::calls::InteractionAddress;

/// Discord lets go of it after fifteen minutes.
const KEPT_FOR: Duration = Duration::from_secs(14 * 60);

/// The message of a component, for its own interaction.
pub const ITS_MESSAGE: &str = "@original";

pub struct Kept {
    address: InteractionAddress,
    message_id: String,
    /// How its address calls it: its identifier, or [`ITS_MESSAGE`].
    reached_as: String,
    /// Which click it was last used by, or opened by.
    click: u64,
    since: Instant,
}

impl Kept {
    pub fn new(
        address: InteractionAddress,
        message_id: &str,
        reached_as: &str,
        click: u64,
    ) -> Self {
        Self {
            address,
            message_id: message_id.to_string(),
            reached_as: reached_as.to_string(),
            click,
            since: Instant::now(),
        }
    }

    pub async fn remove(self) {
        // Dismissed already: nothing is lost.
        if let Err(error) = self.address.remove(&self.reached_as).await {
            tracing::debug!(%error, "ancien sous-panneau non supprimé");
        }
    }
}

type OfMembers = HashMap<String, Kept>;

/// By channel, then by member.
static KEPT: LazyLock<Mutex<HashMap<String, OfMembers>>> = LazyLock::new(Mutex::default);

fn kept() -> MutexGuard<'static, HashMap<String, OfMembers>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Remembers the message `shown`, unless a later click has another one already. Gives the
/// one of the two that is left behind, to remove: a click answered late never leaves a
/// message nobody remembers.
pub fn keep(channel_id: &str, member_id: &str, shown: Kept) -> Option<Kept> {
    let mut kept = kept();
    kept.retain(|_, members| {
        members.retain(|_, one| one.since.elapsed() < KEPT_FOR);
        !members.is_empty()
    });
    let members = kept.entry(channel_id.to_string()).or_default();
    let known = members.get(member_id);
    let is_same = known.is_some_and(|known| known.message_id == shown.message_id);
    if known.is_some_and(|known| known.click > shown.click) {
        return (!is_same).then_some(shown);
    }
    let former = members.insert(member_id.to_string(), shown);
    former.filter(|_| !is_same)
}

pub fn forget(channel_id: &str, member_id: &str) {
    if let Some(members) = kept().get_mut(channel_id) {
        members.remove(member_id);
    }
}

pub fn forget_channel(channel_id: &str) {
    kept().remove(channel_id);
}
