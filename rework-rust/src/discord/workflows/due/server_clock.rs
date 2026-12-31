//! The minutes the schedules are looked at, and what the clocks of the servers show then.
use std::sync::{Mutex, PoisonError};

use runique::{
    chrono::{DurationRound, TimeDelta},
    chrono_tz::Tz,
    prelude::*,
};

use base_scheduling::time_zones::zone_of;
use entities_servers::guild;

const MINUTE: TimeDelta = TimeDelta::minutes(1);
/// Looked at in one go at the most, the current one included.
const MOST_CAUGHT_UP: i32 = 10;

/// The last minute looked at, `None` before the first pass.
static LAST_SWEPT: Mutex<Option<NaiveDateTime>> = Mutex::new(None);

/// `at` without its seconds.
pub(super) fn minute_of(at: NaiveDateTime) -> NaiveDateTime {
    at.duration_trunc(MINUTE).unwrap_or(at)
}

/// `minute`, then those before it that no pass has seen, the latest first: a pass that lasts
/// more than its minute makes the next one skipped.
pub(super) fn minutes_to_sweep(minute: NaiveDateTime) -> Vec<NaiveDateTime> {
    let mut last = LAST_SWEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let previous = last.replace(minute);
    let earlier = (1..MOST_CAUGHT_UP).map(|back| minute - MINUTE * back);
    let unseen = earlier.take_while(|earlier| previous.is_some_and(|previous| *earlier > previous));
    std::iter::once(minute).chain(unseen).collect()
}

/// What the clock of the wall shows, to the minute. The night the clocks go back, two
/// moments an hour apart show the same.
pub(super) fn wall_minute(at: NaiveDateTime, zone: Tz) -> NaiveDateTime {
    minute_of(at.and_utc().with_timezone(&zone).naive_local())
}

/// The time zone of each server.
pub(super) async fn zones(db: &ADb, guild_ids: &[&str]) -> Result<HashMap<String, Tz>, DbErr> {
    let zones = search!(guild::Entity => Id in (guild_ids))
        .into_select()
        .select_only()
        .columns([guild::Column::Id, guild::Column::Timezone])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    let zones = zones.into_iter();
    Ok(zones.map(|(id, zone)| (id, zone_of(Some(&zone)))).collect())
}
