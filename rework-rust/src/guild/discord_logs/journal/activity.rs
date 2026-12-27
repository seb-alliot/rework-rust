//! How much happened in each part of a period, counted by the database.
use chrono_tz::Tz;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::sea_query::{
    Asterisk, Expr, ExprTrait, Func, PgDateTruncUnit, extension::postgres::PgFunc,
};

use super::{
    Reading,
    periods::{Part, Unit},
};
use base_writing::format::iso_date;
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
    pub from: String,
    pub to: String,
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
            from: iso_date(&part.from.naive_utc()),
            to: iso_date(&part.to.naive_utc()),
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
    // The dates are kept in UTC, without a zone.
    let local = || {
        let in_utc = Func::cust("timezone").args([Expr::val("UTC"), Expr::col(Column::DateIso)]);
        Expr::expr(Func::cust("timezone").args([Expr::val(zone.name()), in_utc.into()]))
    };
    let (unit, form) = match span.unit {
        Unit::Day => (PgDateTruncUnit::Day, "YYYY-MM-DD"),
        Unit::Week => (PgDateTruncUnit::Week, "YYYY-MM-DD"),
        Unit::Month => (PgDateTruncUnit::Month, "YYYY-MM"),
    };
    let start = Expr::expr(PgFunc::date_trunc(unit, local()));
    let part_key = Func::cust("to_char").args([start, Expr::val(form)]);
    let hour = Func::cust("date_part").args([Expr::val("hour"), local()]);

    // Grouped by their names: as parameters, two equal expressions differ.
    let by_part = Entity::find()
        .select_only()
        .expr_as(part_key, "part_key")
        .column_as(Column::Module, "part_module")
        .expr_as(Func::count(Expr::col(Asterisk)), "entries")
        .filter(wanted(span.from, span.to))
        .group_by(Expr::col("part_key"))
        .group_by(Expr::col("part_module"))
        .into_tuple::<(String, String, i64)>()
        .all(db);
    let by_hour = Entity::find()
        .select_only()
        .expr_as(hour, "local_hour")
        .expr_as(Func::count(Expr::col(Asterisk)), "entries")
        .filter(wanted(span.from, span.to))
        .group_by(Expr::col("local_hour"))
        .into_tuple::<(f64, i64)>()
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
    let (by_part, mut by_hour, people, previous) =
        tokio::try_join!(by_part, by_hour, people, previous)?;

    let buckets: Vec<Bucket> = span
        .parts(zone)
        .into_iter()
        .map(|part| {
            let mut modules: Vec<_> = by_part
                .iter()
                .filter(|(key, ..)| *key == part.key)
                .collect();
            modules.sort_by_key(|(_, _, count)| std::cmp::Reverse(*count));
            let count = modules.iter().map(|(_, _, count)| count).sum();
            Bucket::of(
                part,
                count,
                modules.first().map(|(_, module, _)| module.clone()),
            )
        })
        .collect();
    let total: i64 = buckets.iter().map(|bucket| bucket.count).sum();
    by_hour.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.total_cmp(&b.0)));
    let days = ((span.to - span.from).num_seconds() as f64 / SECONDS_PER_DAY).max(1.0);
    Ok(Activity {
        granularity: span.unit,
        total,
        previous_total: i64::try_from(previous).unwrap_or(i64::MAX),
        people: people.unwrap_or_default(),
        peak_bucket_key: busiest(&buckets).map(|bucket| bucket.key.clone()),
        peak_hour: by_hour.first().map(|(hour, _)| *hour as i64),
        average_per_day: (total as f64 / days * 10.0).round() / 10.0,
        buckets,
    })
}

/// The first of the busiest parts, `None` when nothing happened.
pub fn busiest(buckets: &[Bucket]) -> Option<&Bucket> {
    let most = buckets.iter().map(|bucket| bucket.count).max()?;
    buckets
        .iter()
        .find(|bucket| bucket.count == most && most > 0)
}
