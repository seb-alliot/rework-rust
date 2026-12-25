//! `GET /analytics/weekly-comparison`: this week, Monday to Sunday in UTC, or
//! this month, against the same one `offset` weeks or months earlier.
//!
//! The period isn't over: set against a whole one it would always show a
//! fall. So the days already gone are also compared with the same days of the
//! earlier period, and both are lined up day by day.
use chrono::{Datelike, Months, NaiveDate};
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Expr, ExprTrait};

use crate::{
    Asked, enter_paid_analysis,
    reading::periods::{days_between, key, leading_whole_number, moved, today},
    rounded,
};
use base::common::web::response::Failure;
use entities_measures::{guild_daily_stat as daily, member_daily_stat as by_member};
use guild_core::access::InGuild;

const FURTHEST_BACK: i64 = 12;

/// What a server did over some days.
#[derive(Default)]
struct Totals {
    messages: i64,
    voice_minutes: i64,
    joins: i64,
    leaves: i64,
    sanctions: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownChanges {
    pub messages_change: i64,
    pub voice_change: i64,
    pub joins_change: i64,
    pub leaves_change: i64,
    pub sanctions_change: i64,
}

impl Totals {
    fn of<'a>(days: impl Iterator<Item = &'a daily::Model>) -> Self {
        days.fold(Self::default(), |mut totals, day| {
            totals.messages += i64::from(day.messages_count);
            totals.voice_minutes += i64::from(day.voice_minutes);
            totals.joins += i64::from(day.members_joined);
            totals.leaves += i64::from(day.members_left);
            totals.sanctions += i64::from(day.sanctions_count);
            totals
        })
    }

    fn shown(&self) -> Value {
        json!({
            "messages": self.messages,
            "voiceMinutes": self.voice_minutes,
            "joins": self.joins,
            "leaves": self.leaves,
            "sanctions": self.sanctions,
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonAnswer<'a> {
    pub mode: &'a str,
    pub offset: i64,
    pub ranges: PeriodComparisonRanges,
    pub this_week: Value,
    pub last_week: Value,
    pub last_week_to_date: Value,
    pub active_members: PeriodComparisonActiveMembers,
    pub changes: ShownChanges,
    pub changes_to_date: ShownChanges,
    pub daily: Vec<ComparedDay>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonActiveMembers {
    pub current: i64,
    pub previous_to_date: i64,
}

#[derive(Serialize)]
pub struct PeriodComparisonRanges {
    pub current: PeriodComparisonRangesCurrent,
    pub previous: PeriodComparisonRangesPrevious,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonRangesPrevious {
    pub start: String,
    pub end: String,
    pub to_date_end: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparisonRangesCurrent {
    pub start: String,
    pub end: String,
    pub elapsed_days: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparedDay {
    pub index: i64,
    pub current_key: Option<String>,
    pub previous_key: Option<String>,
    pub current: Option<Value>,
    pub previous: Option<Value>,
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
    let (start, end, start_before, end_before) = if by_month {
        let (start, end) = month_of(today, 0);
        let (start_before, end_before) = month_of(today, offset.unsigned_abs() as u32);
        (start, end, start_before, end_before)
    } else {
        let start = moved(today, -i64::from(today.weekday().num_days_from_monday()));
        let start_before = moved(start, -7 * offset);
        (start, moved(start, 6), start_before, moved(start_before, 6))
    };
    let elapsed = Ord::min(days_between(start, end), days_between(start, today));
    let same_days_end = moved(start_before, elapsed - 1);

    let guild_id = member.guild_id.as_str();
    // The counters stay with their own server, even inside a network.
    let days = |from: NaiveDate, to: NaiveDate| {
        daily::Entity::find()
            .filter(daily::Column::GuildId.eq(guild_id))
            .filter(daily::Column::DateKey.gte(key(from)))
            .filter(daily::Column::DateKey.lte(key(to)))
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

    let on = |days: &[daily::Model], day: NaiveDate| -> Value {
        let day_key = key(day);
        let found = days.iter().find(|stat| stat.date_key == day_key);
        json!({
            "messages": found.map_or(0, |stat| stat.messages_count),
            "voiceMinutes": found.map_or(0, |stat| stat.voice_minutes),
            "joins": found.map_or(0, |stat| stat.members_joined),
            "leaves": found.map_or(0, |stat| stat.members_left),
            "sanctions": found.map_or(0, |stat| stat.sanctions_count),
            "activeMembers": found.map_or(0, |stat| stat.active_members),
            "peakOnline": found.map_or(0, |stat| stat.peak_online),
        })
    };
    let length = Ord::max(
        days_between(start, end),
        days_between(start_before, end_before),
    );
    let side_by_side: Vec<_> = (0..length)
        .map(|index| {
            let day = moved(start, index);
            let day_before = moved(start_before, index);
            ComparedDay {
                index,
                current_key: (day <= end).then(|| key(day)),
                previous_key: (day_before <= end_before).then(|| key(day_before)),
                current: (day <= today && day <= end).then(|| on(&now, day)),
                previous: (day_before <= end_before).then(|| on(&before, day_before)),
            }
        })
        .collect();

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
        this_week: this_period.shown(),
        last_week: last_period.shown(),
        last_week_to_date: last_period_so_far.shown(),
        active_members: PeriodComparisonActiveMembers {
            current: active_now,
            previous_to_date: active_before,
        },
        changes: this_period.changes_from(&last_period),
        changes_to_date: this_period.changes_from(&last_period_so_far),
        daily: side_by_side,
    })
    .into_response())
}

/// The members who wrote or spoke between two days, each counted once.
async fn active_members(
    db: &ADb,
    guild_id: &str,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<i64, DbErr> {
    let was_active = Condition::any()
        .add(by_member::Column::MessagesCount.gt(0))
        .add(by_member::Column::VoiceMinutes.gt(0));
    let counted = by_member::Entity::find()
        .select_only()
        .column_as(
            Expr::col(by_member::Column::UserId).count_distinct(),
            "members",
        )
        .filter(by_member::Column::GuildId.eq(guild_id))
        .filter(by_member::Column::DateKey.gte(key(from)))
        .filter(by_member::Column::DateKey.lte(key(to)))
        .filter(was_active)
        .into_tuple::<i64>()
        .one(db)
        .await?;
    Ok(counted.unwrap_or(0))
}
