//! The last thirty minutes of a server, each counted apart. A minute is told by its number
//! since 1970.
use std::collections::BTreeMap;

use runique::prelude::{HashMap, HashSet};

pub const MINUTES: i64 = 30;
/// Those the rhythm is measured on.
const LATEST: i64 = 5;
const MOST_CHANNELS: usize = 6;

#[derive(Default)]
struct Minute {
    messages: u32,
    joins: u32,
    leaves: u32,
    authors: HashSet<u64>,
    channels: HashMap<u64, u32>,
}

#[derive(Default)]
pub struct Window(BTreeMap<i64, Minute>);

pub struct CountedMinute {
    pub minute: i64,
    pub messages: u32,
    pub joins: u32,
    pub leaves: u32,
}

pub struct Summary {
    /// All thirty, the oldest first.
    pub minutes: Vec<CountedMinute>,
    pub messages: u32,
    pub joins: u32,
    pub leaves: u32,
    pub authors: usize,
    pub per_minute: f64,
    /// Where most was written, the first ahead.
    pub channels: Vec<(u64, u32)>,
}

impl Window {
    pub fn add_message(&mut self, minute: i64, channel: u64, author: u64) {
        let there = self.0.entry(minute).or_default();
        there.messages += 1;
        there.authors.insert(author);
        *there.channels.entry(channel).or_default() += 1;
    }

    pub fn add_arrival(&mut self, minute: i64) {
        self.0.entry(minute).or_default().joins += 1;
    }

    pub fn add_departure(&mut self, minute: i64) {
        self.0.entry(minute).or_default().leaves += 1;
    }

    /// Forgets what came out of the window; whether nothing is left.
    pub fn forget_before(&mut self, now: i64) -> bool {
        self.0 = self.0.split_off(&(now - MINUTES + 1));
        self.0.is_empty()
    }

    pub fn messages_in(&self, channel: u64, now: i64) -> u32 {
        let minutes = self.0.range(now - MINUTES + 1..=now);
        minutes
            .filter_map(|(_, minute)| minute.channels.get(&channel))
            .sum()
    }

    pub fn summary(&self, now: i64) -> Summary {
        let mut minutes = Vec::new();
        let mut authors: HashSet<u64> = HashSet::new();
        let mut channels: HashMap<u64, u32> = HashMap::new();
        let (mut messages, mut joins, mut leaves, mut lately) = (0, 0, 0, 0);
        for number in now - MINUTES + 1..=now {
            let mut counted = CountedMinute {
                minute: number,
                messages: 0,
                joins: 0,
                leaves: 0,
            };
            if let Some(minute) = self.0.get(&number) {
                counted.messages = minute.messages;
                counted.joins = minute.joins;
                counted.leaves = minute.leaves;
                messages += minute.messages;
                joins += minute.joins;
                leaves += minute.leaves;
                if number > now - LATEST {
                    lately += minute.messages;
                }
                authors.extend(&minute.authors);
                for (channel, written) in &minute.channels {
                    *channels.entry(*channel).or_default() += written;
                }
            }
            minutes.push(counted);
        }
        Summary {
            minutes,
            messages,
            joins,
            leaves,
            authors: authors.len(),
            // To a tenth, which a fifth always is.
            per_minute: f64::from(lately * 2) / 10.0,
            channels: first_of(channels),
        }
    }
}

/// The channels with the largest counts; at the same count, always in the same order.
pub fn first_of(counted: HashMap<u64, u32>) -> Vec<(u64, u32)> {
    let mut counted: Vec<_> = counted.into_iter().collect();
    counted.sort_unstable_by(|(a, more), (b, less)| less.cmp(more).then(a.cmp(b)));
    counted.truncate(MOST_CHANNELS);
    counted
}
