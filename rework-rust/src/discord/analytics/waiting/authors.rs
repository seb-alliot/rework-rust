//! Who wrote in each channel today: a count of different members can't be added up, so the
//! day's own is kept until the next.
use runique::prelude::{HashMap, HashSet, NaiveDate};

/// The server, the channel, the day.
type Key = (u64, u64, NaiveDate);

#[derive(Default)]
pub(super) struct Authors {
    day: NaiveDate,
    of_channels: HashMap<Key, HashSet<u64>>,
}

impl Authors {
    /// How many different members wrote there that day, `author` among them.
    pub fn with(&mut self, key: Key, author: u64) -> i32 {
        let (_, _, day) = key;
        if day > self.day {
            self.day = day;
            self.of_channels.retain(|(_, _, kept), _| *kept == day);
        }
        let authors = self.of_channels.entry(key).or_default();
        authors.insert(author);
        i32::try_from(authors.len()).unwrap_or(i32::MAX)
    }
}
