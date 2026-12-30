//! Who waits for an answer. A member who speaks opens a turn in the channel; what they add
//! alone goes on with it. Another who writes there within six hours answers it, else it
//! stays without an answer.
use runique::prelude::{Deserialize, HashMap, Serialize};

const LONGEST_WAIT_MS: i64 = 6 * 3600 * 1000;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub struct Turn {
    pub guild: u64,
    /// Where it counts: the channel of the thread, for one spoken in a thread.
    pub channel: u64,
    pub author: u64,
    /// In milliseconds.
    pub at: i64,
}

pub struct EndedTurn {
    pub guild: u64,
    pub channel: u64,
    /// When it was opened: it counts that day.
    pub at: i64,
    /// How long it waited; `None` when nobody answered in time.
    pub seconds: Option<i32>,
}

impl Turn {
    fn ended(self, seconds: Option<i32>) -> EndedTurn {
        EndedTurn {
            guild: self.guild,
            channel: self.channel,
            at: self.at,
            seconds,
        }
    }
}

/// The open turns, by channel or thread.
#[derive(Default, Deserialize, Serialize)]
pub struct Turns(HashMap<u64, Turn>);

impl Turns {
    /// A member speaks in `place`. Gives the turn this ends.
    pub fn speak(&mut self, place: u64, turn: Turn) -> Option<EndedTurn> {
        let Some(open) = self.0.get(&place).copied() else {
            self.0.insert(place, turn);
            return None;
        };
        let waited = turn.at - open.at;
        let is_in_time = waited <= LONGEST_WAIT_MS;
        // Messages are handled side by side: one may come after the next.
        if waited < 0 || (is_in_time && open.author == turn.author) {
            return None;
        }
        self.0.insert(place, turn);
        // To the nearest second.
        let seconds = i32::try_from((waited + 500) / 1000).ok();
        Some(open.ended(seconds.filter(|_| is_in_time)))
    }

    /// Ends those nobody answered in time.
    pub fn end_old(&mut self, now: i64) -> Vec<EndedTurn> {
        let mut ended = Vec::new();
        self.0.retain(|_, turn| {
            let is_open = now - turn.at <= LONGEST_WAIT_MS;
            if !is_open {
                ended.push(turn.ended(None));
            }
            is_open
        });
        ended
    }

    /// Somebody spoke there and it wasn't followed: nobody knows who answered whom.
    pub fn forget_in(&mut self, place: u64) {
        self.0.remove(&place);
    }

    /// The channel is gone, with its threads.
    pub fn forget_channel(&mut self, channel: u64) {
        self.0.retain(|_, turn| turn.channel != channel);
    }

    pub fn forget_server(&mut self, guild: u64) {
        self.0.retain(|_, turn| turn.guild != guild);
    }
}
