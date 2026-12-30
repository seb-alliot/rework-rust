//! Since when each member is in their voice channel, and the last changes of channel: what
//! follows a change may run after the next one. Discord doesn't say since when somebody
//! already there at the start is.
use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::prelude::{HashMap, LazyLock, NaiveDateTime};
use twilight_model::voice::VoiceState;

use base_database::db::now;

const MOST_KEPT: usize = 1_000;

/// A member who entered a voice channel, left it, or went from one to another.
#[derive(Clone, Copy)]
pub struct Move {
    guild_id: u64,
    member_id: u64,
    from: Option<u64>,
    to: Option<u64>,
    /// Since when they were in the channel they left. `None` when this bot didn't see
    /// them enter it.
    pub there_since: Option<NaiveDateTime>,
    pub at: NaiveDateTime,
}

#[derive(Default)]
struct Known {
    /// By server and member.
    since: HashMap<(u64, u64), NaiveDateTime>,
    last: VecDeque<Move>,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Move {
    /// `None` when the member stayed where they were: a microphone cut, say.
    fn now(state: &VoiceState, before: Option<&str>) -> Option<Self> {
        let from = before.and_then(|channel_id| channel_id.parse().ok());
        let to = state.channel_id.map(|id| id.get());
        (from != to).then_some(Self {
            guild_id: state.guild_id?.get(),
            member_id: state.user_id.get(),
            from,
            to,
            there_since: None,
            at: now(),
        })
    }

    fn is_same(&self, other: &Self) -> bool {
        (self.guild_id, self.member_id, self.from, self.to)
            == (other.guild_id, other.member_id, other.from, other.to)
    }
}

/// Keeps what the event says, in the order they come.
pub(super) fn note(state: &VoiceState, before: Option<&str>) {
    let Some(mut seen) = Move::now(state, before) else {
        return;
    };
    let member = (seen.guild_id, seen.member_id);
    let mut known = known();
    let since = match seen.to {
        Some(_) => known.since.insert(member, seen.at),
        None => known.since.remove(&member),
    };
    // Somebody who comes from nowhere left unseen: what was known of them is over.
    seen.there_since = since.filter(|_| seen.from.is_some());
    if known.last.len() >= MOST_KEPT {
        known.last.pop_front();
    }
    known.last.push_back(seen);
}

/// The change an event tells of, `before` being the channel the member was in until then.
/// `None` when they stayed there.
pub fn told_by(state: &VoiceState, before: Option<&str>) -> Option<Move> {
    let asked = Move::now(state, before)?;
    let known = known();
    let seen = known.last.iter().rev().find(|seen| seen.is_same(&asked));
    Some(seen.copied().unwrap_or(asked))
}
