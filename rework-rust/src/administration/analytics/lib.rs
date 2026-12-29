//! `/api/admin/analytics`: how servers come to Kotbo, what they pay and what
//! they use. Read only, except for the alert thresholds.
pub mod alerts;
pub mod cohorts;
pub mod csv_export;
pub mod dashboard_usage;
pub mod funnel;
pub mod module_conversion;
pub mod module_fleet;
pub mod revenue;
pub mod risks;
mod routes;
pub mod segments;
pub mod servers;
pub mod setup_funnel;

use runique::chrono::{Days, TimeDelta};
use runique::chrono_tz::Europe::Paris;
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use base_cache::shared_with_bot::{keep_text, kept_text};
use base_web::request::text_asked;
use base_web::response::{Failure, json_text, written};
use base_writing::sent_values::date_in;
use bot_administrators::{Admin, server_names};

pub use routes::routes;

const DAY_KEY: &str = "%Y-%m-%d";
const USUAL_DAYS: i64 = 30;
/// Up to a week, the bot calls a reading a live one.
const LIVE_DAYS: i64 = 7;
/// How long the bot keeps what it read of the telemetry.
const KEPT_SECONDS: u64 = 300;

/// What an address asks, by name.
pub type Asked = HashMap<String, String>;

/// Whether the period before is asked too, to compare.
fn compares(asked: &Asked) -> bool {
    text_asked(asked, "compare") == Some("previous")
}

/// The time a reading is about, and as long just before.
struct Period {
    from: NaiveDateTime,
    to: NaiveDateTime,
    previous_from: NaiveDateTime,
    is_live: bool,
}

impl Period {
    /// From `from` to `to`, the last thirty days by default.
    fn asked(asked: &Asked) -> Result<Self, Failure> {
        let date = |name: &str| match text_asked(asked, name) {
            None => Ok(None),
            Some(date) => date_in(date).map(Some).ok_or_else(|| {
                let why = t("api.value_invalid");
                Failure::refused(StatusCode::BAD_REQUEST, &why)
            }),
        };
        let to = date("to")?.unwrap_or_else(|| Utc::now().naive_utc());
        let from = date("from")?.unwrap_or(to - TimeDelta::days(USUAL_DAYS));
        let length = (to - from).max(TimeDelta::days(1));
        Ok(Self {
            from,
            to,
            previous_from: from - length,
            is_live: length <= TimeDelta::days(LIVE_DAYS),
        })
    }
}

/// The day of `date` in Paris: the daily counts are cut there.
fn paris_day(date: NaiveDateTime) -> String {
    let date = date.and_utc().with_timezone(&Paris);
    date.format(DAY_KEY).to_string()
}

/// The UTC days a reading of the telemetry covers, both included.
#[derive(Clone, Copy)]
struct UtcDays {
    first: NaiveDate,
    last: NaiveDate,
}

impl UtcDays {
    /// From `from` to `to`, the last thirty days by default or when a date
    /// can't be read.
    fn asked(asked: &Asked) -> Self {
        let day = |name| {
            text_asked(asked, name)
                .and_then(date_in)
                .map(|date| date.date())
        };
        let last = day("to").unwrap_or_else(|| Utc::now().date_naive());
        let first = day("from").unwrap_or(last - Days::new(29));
        Self { first, last }
    }

    fn count(self) -> i64 {
        ((self.last - self.first).num_days() + 1).max(1)
    }

    /// As many days, just before.
    fn before(self) -> Self {
        Self {
            first: self.first - TimeDelta::days(self.count()),
            last: self.first - Days::new(1),
        }
    }

    /// The first and the last days, as the counts are kept under them.
    fn keys(self) -> (String, String) {
        (day_key(self.first), day_key(self.last))
    }

    fn each(self) -> impl Iterator<Item = String> {
        let days = self.first.iter_days();
        days.take_while(move |day| *day <= self.last).map(day_key)
    }
}

fn day_key(day: NaiveDate) -> String {
    day.format(DAY_KEY).to_string()
}

/// What is kept under `key`, else what `read` finds, then kept a while (the
/// bot's `cache.wrap`, under the same keys).
async fn kept_or_read<Read: Serialize>(
    engine: &AEngine,
    key: &str,
    read: impl Future<Output = Result<Read, DbErr>>,
) -> Result<Response, Failure> {
    if let Some(kept) = kept_text(engine, key).await {
        return Ok(json_text(kept));
    }
    let found = written(&Box::pin(read).await?)?;
    keep_text(engine, key, &found, KEPT_SECONDS).await;
    Ok(json_text(found))
}

/// `{}`, for what the dashboard expects and nobody measures yet.
#[derive(Serialize)]
struct Unmeasured {}

/// To the nearest whole number, a half going up as in JavaScript.
fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}

/// `part` of `whole` in percent, with one decimal; 0 of nothing.
fn percent(part: i64, whole: i64) -> f64 {
    if whole <= 0 {
        return 0.0;
    }
    rounded(part as f64 / whole as f64 * 100.0 * 10.0) / 10.0
}

/// `total` shared between `count`, to the nearest whole number; 0 for none.
fn average(total: i64, count: i64) -> i64 {
    if count <= 0 {
        return 0;
    }
    rounded(total as f64 / count as f64) as i64
}

/// The middle value, between the two of the middle for an even count; `None`
/// without any.
fn median(mut values: Vec<i64>) -> Option<i64> {
    values.sort_unstable();
    let middle = values.len() / 2;
    let upper = *values.get(middle)?;
    if values.len() % 2 == 1 {
        return Some(upper);
    }
    Some((values[middle - 1] + upper + 1).div_euclid(2))
}

/// The seconds from `start` to `end`, 0 when it comes before.
fn seconds_between(start: NaiveDateTime, end: NaiveDateTime) -> i64 {
    let milliseconds = (end - start).num_milliseconds();
    (milliseconds + 500).div_euclid(1000).max(0)
}

/// The sum of `column` over the rows `rows` picks.
async fn sum_of<E: EntityTrait>(
    db: &ADb,
    rows: Select<E>,
    column: E::Column,
) -> Result<i64, DbErr> {
    let sum: Option<Option<i64>> = rows
        .select_only()
        .column_as(column.sum(), "total")
        .into_tuple()
        .one(db)
        .await?;
    Ok(sum.flatten().unwrap_or(0))
}

/// The names of servers, and what to call one nobody knows.
struct Names(HashMap<String, String>);

impl Names {
    async fn of(db: &ADb, ids: &HashSet<&str>) -> Result<Self, DbErr> {
        server_names::names_of_servers(db, ids).await.map(Self)
    }

    fn get(&self, id: &str) -> String {
        match self.0.get(id) {
            Some(name) => name.clone(),
            None => tf("api.unnamed_server", &[id]),
        }
    }
}
