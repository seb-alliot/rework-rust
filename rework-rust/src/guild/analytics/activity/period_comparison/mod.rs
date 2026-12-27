//! `GET /analytics/weekly-comparison`: this week, Monday to Sunday in UTC, or
//! this month, against the same one `offset` weeks or months earlier.
//!
//! The period isn't over: set against a whole one it would always show a
//! fall. So the days already gone are also compared with the same days of the
//! earlier period, and both are lined up day by day.
mod answers;

pub use answers::{
    ComparedDay, FiguresOfDay, PeriodComparisonActiveMembers, PeriodComparisonAnswer,
    PeriodComparisonRanges, PeriodComparisonRangesCurrent, PeriodComparisonRangesPrevious,
    ShownChanges, Totals,
};
use chrono::{Datelike, Months, NaiveDate};
use runique::prelude::*;
use sea_orm::DerivePartialModel;

use crate::{
    Asked,
    activity::counters::active_members,
    enter_paid_analysis,
    reading::periods::{days_between, key, leading_whole_number, moved, today},
    rounded,
};
use base_web::response::Failure;
use entities_measures::guild_daily_stat as daily;
use guild_core::access::InGuild;

const FURTHEST_BACK: i64 = 12;

/// What a server did on a day.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "daily::Entity")]
struct Day {
    date_key: String,
    messages_count: i32,
    voice_minutes: i32,
    members_joined: i32,
    members_left: i32,
    sanctions_count: i32,
    active_members: i32,
    peak_online: i32,
}

impl Totals {
    fn of<'a>(days: impl Iterator<Item = &'a Day>) -> Self {
        days.fold(Self::default(), |mut totals, day| {
            totals.messages += i64::from(day.messages_count);
            totals.voice_minutes += i64::from(day.voice_minutes);
            totals.joins += i64::from(day.members_joined);
            totals.leaves += i64::from(day.members_left);
            totals.sanctions += i64::from(day.sanctions_count);
            totals
        })
    }

    /// By how many percent each total moved from `before`.
    fn changes_from(&self, before: &Self) -> ShownChanges {
        ShownChanges {
            messages_change: change(self.messages, before.messages),
            voice_change: change(self.voice_minutes, before.voice_minutes),
            joins_change: change(self.joins, before.joins),
            leaves_change: change(self.leaves, before.leaves),
            sanctions_change: change(self.sanctions, before.sanctions),
        }
    }
}

/// From nothing, anything is a rise of 100 %.
fn change(now: i64, before: i64) -> i64 {
    if before == 0 {
        return if now > 0 { 100 } else { 0 };
    }
    rounded((now - before) as f64 / before as f64 * 100.0) as i64
}

/// The first and the last day of the month of `day`, `back` months earlier.
fn month_of(day: NaiveDate, back: u32) -> (NaiveDate, NaiveDate) {
    let first = day.with_day(1).unwrap_or(day);
    let first = first.checked_sub_months(Months::new(back)).unwrap_or(first);
    let next = first.checked_add_months(Months::new(1)).unwrap_or(first);
    (first, moved(next, -1))
}

impl From<&Day> for FiguresOfDay {
    fn from(day: &Day) -> Self {
        Self {
            messages: day.messages_count,
            voice_minutes: day.voice_minutes,
            joins: day.members_joined,
            leaves: day.members_left,
            sanctions: day.sanctions_count,
            active_members: day.active_members,
            peak_online: day.peak_online,
        }
    }
}

/// The period under way and the one it is set against, each with its first and
/// its last day.
struct Periods {
    start: NaiveDate,
    end: NaiveDate,
    start_before: NaiveDate,
    end_before: NaiveDate,
}

impl Periods {
    /// The week or the month of `today`, and the same one `offset` earlier.
    fn of(today: NaiveDate, by_month: bool, offset: i64) -> Self {
        let ((start, end), (start_before, end_before)) = if by_month {
            let back = offset.unsigned_abs() as u32;
            (month_of(today, 0), month_of(today, back))
        } else {
            let start = moved(today, -i64::from(today.weekday().num_days_from_monday()));
            let start_before = moved(start, -7 * offset);
            (
                (start, moved(start, 6)),
                (start_before, moved(start_before, 6)),
            )
        };
        Self {
            start,
            end,
            start_before,
            end_before,
        }
    }

    /// Both lined up day by day; the days to come have no figures.
    fn side_by_side(&self, today: NaiveDate, now: &[Day], before: &[Day]) -> Vec<ComparedDay> {
        let by_key = |days: &[Day]| -> HashMap<String, FiguresOfDay> {
            days.iter()
                .map(|day| (day.date_key.clone(), day.into()))
                .collect()
        };
        let (mut now, mut before) = (by_key(now), by_key(before));
        let length = Ord::max(
            days_between(self.start, self.end),
            days_between(self.start_before, self.end_before),
        );
        (0..length)
            .map(|index| {
                let day = moved(self.start, index);
                let day_before = moved(self.start_before, index);
                let current_key = (day <= self.end).then(|| key(day));
                let previous_key = (day_before <= self.end_before).then(|| key(day_before));
                let seen = current_key.as_ref().filter(|_| day <= today);
                ComparedDay {
                    index,
                    current: seen.map(|day| now.remove(day).unwrap_or_default()),
                    previous: previous_key
                        .as_ref()
                        .map(|day| before.remove(day).unwrap_or_default()),
                    current_key,
                    previous_key,
                }
            })
            .collect()
    }
}

/// `GET /analytics/weekly-comparison?offset=&mode=`: `mode` is `week` or
/// `month`, `offset` 1 to 12 periods back.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    // An offset that can't be read is one period back: the bot answered 500.
    let offset = asked
        .get("offset")
        .and_then(|sent| leading_whole_number(sent))
        .unwrap_or(1)
        .clamp(1, FURTHEST_BACK);
    let by_month = asked.get("mode").is_some_and(|mode| mode == "month");

    let today = today();
    let periods = Periods::of(today, by_month, offset);
    let Periods {
        start,
        end,
        start_before,
        end_before,
    } = periods;
    let elapsed = Ord::min(days_between(start, end), days_between(start, today));
    let same_days_end = moved(start_before, elapsed - 1);

    let guild_id = member.guild_id.as_str();
    // The counters stay with their own server, even inside a network.
    let days = |from: NaiveDate, to: NaiveDate| {
        daily::Entity::find()
            .filter(daily::Column::GuildId.eq(guild_id))
            .filter(daily::Column::DateKey.gte(key(from)))
            .filter(daily::Column::DateKey.lte(key(to)))
            .into_partial_model::<Day>()
            .all(db)
    };
    let (now, before, active_now, active_before) = tokio::try_join!(
        days(start, end),
        days(start_before, end_before),
        active_members(db, guild_id, start, end),
        active_members(
            db,
            guild_id,
            start_before,
            Ord::min(same_days_end, end_before)
        ),
    )?;

    let same_days_key = key(same_days_end);
    let this_period = Totals::of(now.iter());
    let last_period = Totals::of(before.iter());
    let last_period_so_far = Totals::of(before.iter().filter(|day| day.date_key <= same_days_key));

    Ok(Json(PeriodComparisonAnswer {
        mode: if by_month { "month" } else { "week" },
        offset,
        ranges: PeriodComparisonRanges {
            current: PeriodComparisonRangesCurrent {
                start: key(start),
                end: key(end),
                elapsed_days: elapsed,
            },
            previous: PeriodComparisonRangesPrevious {
                start: key(start_before),
                end: key(end_before),
                to_date_end: same_days_key,
            },
        },
        active_members: PeriodComparisonActiveMembers {
            current: active_now,
            previous_to_date: active_before,
        },
        changes: this_period.changes_from(&last_period),
        changes_to_date: this_period.changes_from(&last_period_so_far),
        this_week: this_period,
        last_week: last_period,
        last_week_to_date: last_period_so_far,
        daily: periods.side_by_side(today, &now, &before),
    })
    .into_response())
}
