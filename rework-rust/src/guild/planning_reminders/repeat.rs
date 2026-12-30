//! How a reminder comes back: every day, every week or every month, at the hour the
//! clocks of the server showed the first time (`reminderRepeat.ts`).
use runique::chrono::{Days, Months, TimeZone, Timelike};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use base_database::db::read_column;
use base_scheduling::{calendar::instant_at, time_zones::zone_of};
use entities_servers::guild;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Daily,
    Weekly,
    Monthly,
}

impl Repeat {
    /// `None` for a name that isn't one: the reminder then leaves once.
    pub fn named(name: &str) -> Option<Self> {
        let all = [Self::Daily, Self::Weekly, Self::Monthly];
        all.into_iter().find(|repeat| repeat.name() == name)
    }

    /// As the database keeps it, and as the texts are named.
    pub fn name(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    /// The first time after `after`. Counted from the `first` one and not from the last: a
    /// reminder of the 31st goes back to it after February. `None` past what a calendar
    /// holds.
    pub fn next_after(
        self,
        first: NaiveDateTime,
        zone: Tz,
        after: NaiveDateTime,
    ) -> Option<NaiveDateTime> {
        let on_the_clock = zone.from_utc_datetime(&first).naive_local();
        let on_the_clock = on_the_clock.with_second(0)?.with_nanosecond(0)?;
        let time = |step: u32| {
            let there = match self {
                Self::Daily => on_the_clock.checked_add_days(Days::new(step.into())),
                Self::Weekly => on_the_clock.checked_add_days(Days::new(u64::from(step) * 7)),
                // The last day of the months too short.
                Self::Monthly => on_the_clock.checked_add_months(Months::new(step)),
            };
            there.map(|there| instant_at(zone, there))
        };
        // Divided by the longest period, so that none is skipped.
        let longest = match self {
            Self::Daily => 1,
            Self::Weekly => 7,
            Self::Monthly => 31,
        };
        let steps = (after - first).num_days() / longest;
        let start = u32::try_from(steps).unwrap_or(0).max(1);
        (start..).map_while(time).find(|time| *time > after)
    }
}

/// The time zone of the server, the usual one for a server the database doesn't know.
pub async fn zone_on(db: &ADb, guild_id: &str) -> Result<Tz, DbErr> {
    let owner = (guild::Column::Id, guild_id);
    let saved = read_column::<guild::Entity, String>(db, guild::Column::Timezone, owner).await?;
    Ok(zone_of(saved.as_deref()))
}
