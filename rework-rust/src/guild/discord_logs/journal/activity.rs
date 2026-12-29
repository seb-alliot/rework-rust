//! How much happened in each part of a period, counted by the database.
use runique::chrono::{TimeZone, Timelike};
use runique::chrono_tz::Tz;
use runique::sea_orm::sea_query::{Asterisk, Expr, ExprTrait, Func};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    Reading,
    periods::{Part, Unit},
};
use base_database::quarters::{quarter_of, start_of_quarter};
use base_writing::format::IsoDate;
use entities_settings::dashboard_audit_log::{Column, Entity};

const SECONDS_PER_DAY: f64 = 86_400.0;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub buckets: Vec<Bucket>,
    pub granularity: Unit,
    pub total: i64,
    /// Of the period as long just before.
    pub previous_total: i64,
    pub people: i64,
    pub peak_bucket_key: Option<String>,
    /// The busiest hour, on the clock asked for.
    pub peak_hour: Option<i64>,
    pub average_per_day: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    pub key: String,
    pub label: String,
    pub from: IsoDate,
    pub to: IsoDate,
    pub count: i64,
    pub top_module: Option<String>,
    /// The same, for the page.
    #[serde(skip)]
    pub part: Part,
}

impl Bucket {
    pub fn of(part: Part, count: i64, top_module: Option<String>) -> Self {
        Self {
            key: part.key.clone(),
            label: part.key.clone(),
            from: IsoDate(part.from.naive_utc()),
            to: IsoDate(part.to.naive_utc()),
            count,
            top_module,
            part,
        }
    }
}

pub async fn count(db: &ADb, reading: &Reading<'_>, zone: &Tz) -> Result<Activity, DbErr> {
    let span = &reading.span;
    let wanted = |from, to| {
        reading
            .filters
            .condition(reading.guild_id, reading.source, (from, to))
    };
    // PostgreSQL doesn't know the name of every time zone we accept: it gets the
    // instants the parts start at, in order, the first one at the start of the period.
    let parts = span.parts(zone);
    let starts: Vec<NaiveDateTime> = parts.iter().map(|part| part.from.naive_utc()).collect();
    // The number of starts up to the date, which is the place of its part.
    let place = Func::cust("width_bucket").args([Expr::col(Column::DateIso), Expr::val(starts)]);

    // Grouped by their names: as parameters, two equal expressions differ.
    let by_part = Entity::find()
        .select_only()
        .expr_as(place, "part_place")
        .column_as(Column::Module, "part_module")
        .expr_as(Func::count(Expr::col(Asterisk)), "entries")
        .filter(wanted(span.from, span.to))
        .group_by(Expr::col("part_place"))
        .group_by(Expr::col("part_module"))
        .into_tuple::<(i32, String, i64)>()
        .all(db);
    let by_quarter = Entity::find()
        .select_only()
        .expr_as(quarter_of(Column::DateIso), "quarter")
        .expr_as(Func::count(Expr::col(Asterisk)), "entries")
        .filter(wanted(span.from, span.to))
        .group_by(Expr::col("quarter"))
        .into_tuple::<(i64, i64)>()
        .all(db);
    let people = Entity::find()
        .select_only()
        .column_as(Expr::col(Column::User).count_distinct(), "people")
        .filter(wanted(span.from, span.to))
        .into_tuple::<i64>()
        .one(db);
    let previous = Entity::find()
        .filter(wanted(span.previous_from(), span.from))
        .count(db);
    let (by_part, by_quarter, people, previous) =
        tokio::try_join!(by_part, by_quarter, people, previous)?;

    let mut counted: HashMap<i32, (i64, Option<(i64, String)>)> = HashMap::new();
    for (place, module, count) in by_part {
        let (total, top) = counted.entry(place).or_default();
        *total += count;
        if top.as_ref().is_none_or(|(most, _)| count > *most) {
            *top = Some((count, module));
        }
    }
    let buckets: Vec<Bucket> = (1..)
        .zip(parts)
        .map(|(place, part)| {
            let (count, top) = counted.remove(&place).unwrap_or_default();
            Bucket::of(part, count, top.map(|(_, module)| module))
        })
        .collect();
    let total: i64 = buckets.iter().map(|bucket| bucket.count).sum();

    let days = ((span.to - span.from).num_seconds() as f64 / SECONDS_PER_DAY).max(1.0);
    Ok(Activity {
        granularity: span.unit,
        total,
        previous_total: i64::try_from(previous).unwrap_or(i64::MAX),
        people: people.unwrap_or_default(),
        peak_bucket_key: busiest(&buckets).map(|bucket| bucket.key.clone()),
        peak_hour: busiest_hour(&by_quarter, zone),
        average_per_day: (total as f64 / days * 10.0).round() / 10.0,
        buckets,
    })
}

/// The busiest hour on the clock of `zone`, the earliest of those as busy.
fn busiest_hour(by_quarter: &[(i64, i64)], zone: &Tz) -> Option<i64> {
    let mut by_hour = [0; 24];
    for (quarter, entries) in by_quarter {
        if let Some(start) = start_of_quarter(*quarter) {
            by_hour[zone.from_utc_datetime(&start).hour() as usize] += entries;
        }
    }
    let most = by_hour.into_iter().max().filter(|most| *most > 0)?;
    (0..)
        .zip(by_hour)
        .find_map(|(hour, entries)| (entries == most).then_some(hour))
}

/// The first of the busiest parts, `None` when nothing happened.
pub fn busiest(buckets: &[Bucket]) -> Option<&Bucket> {
    let most = buckets.iter().map(|bucket| bucket.count).max()?;
    buckets
        .iter()
        .find(|bucket| bucket.count == most && most > 0)
}
