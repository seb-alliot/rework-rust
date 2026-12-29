//! Counting by hour at a reader's wall clock without naming their time zone to
//! PostgreSQL: it doesn't know every name we accept. The database counts by
//! quarter of an hour in UTC. Every time zone is so many quarters away from
//! UTC, so a whole quarter falls in the same hour of the reader.
use runique::chrono::DateTime;
use runique::prelude::*;
use sea_query::{ExprTrait, Func};

const QUARTER_SECONDS: i32 = 900;

/// The quarter of an hour `date` falls in, counted from 1970.
pub fn quarter_of(date: impl ColumnTrait) -> Expr {
    let seconds = Func::cust("date_part").args([Expr::val("epoch"), Expr::col(date)]);
    let quarter = Func::cust("floor").arg(Expr::expr(seconds).div(Expr::val(QUARTER_SECONDS)));
    Expr::expr(quarter).cast_as("bigint")
}

/// The instant `quarter` starts at, in UTC.
pub fn start_of_quarter(quarter: i64) -> Option<NaiveDateTime> {
    let seconds = quarter.checked_mul(i64::from(QUARTER_SECONDS))?;
    Some(DateTime::from_timestamp(seconds, 0)?.naive_utc())
}
