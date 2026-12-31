//! How long Discord takes to answer each connection of the bot.
use std::sync::Mutex;

use base_locks::LockAnyway;
use runique::prelude::{Duration, HashMap, LazyLock};

/// The last answer, by the number of the connection.
static LAST: LazyLock<Mutex<HashMap<u32, Duration>>> = LazyLock::new(Mutex::default);

pub fn heard(connection: u32, latency: Duration) {
    LAST.lock_anyway().insert(connection, latency);
}

/// The mean of the connections, in milliseconds; `-1` until Discord answered one, as
/// discord.js says.
pub fn mean_in_ms() -> i64 {
    let last = LAST.lock_anyway();
    let Ok(count @ 1..) = u32::try_from(last.len()) else {
        return -1;
    };
    let mean = last.values().sum::<Duration>() / count;
    i64::try_from((mean + Duration::from_micros(500)).as_millis()).unwrap_or(i64::MAX)
}
