//! The instants a summary covers, as the bot's `/analytics` reads them.
use chrono::{DateTime, Days, NaiveDateTime, NaiveTime, SubsecRound, Utc};
use runique::prelude::{StatusCode, serde_json::Value};

use super::super::Asked;
use crate::reading::periods::{day_of_key, key, leading_whole_number, text_asked};
use base::common::web::response::Failure;

const DAY_MILLISECONDS: i64 = 24 * 3600 * 1000;
const USUAL_DAYS: i64 = 30;
/// A longer period is read by week.
const MOST_SINGLE_DAYS: i64 = 90;

pub(super) struct Period {
    pub now: NaiveDateTime,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    pub days: i64,
    pub by_half_hour: bool,
}

impl Period {
    pub fn asked(asked: &Asked) -> Result<Self, Failure> {
        // JavaScript dates stop at the millisecond.
        let now = Utc::now().naive_utc().trunc_subsecs(3);
        let (start, end, days) = match text_asked(asked, "startDate") {
            Some(start) => {
                let start = instant(start)?;
                let end = text_asked(asked, "endDate").map_or(Ok(now), instant)?;
                let length = (end - start).num_milliseconds().abs();
                (
                    start,
                    end,
                    (length + DAY_MILLISECONDS - 1) / DAY_MILLISECONDS,
                )
            }
            None => {
                let days = text_asked(asked, "period")
                    .and_then(leading_whole_number)
                    .unwrap_or(USUAL_DAYS)
                    .clamp(1, 365);
                (before(now, days), now, days)
            }
        };
        let by_half_hour =
            days == 1 || text_asked(asked, "granularity").is_some_and(|step| step == "30");
        Ok(Self {
            now,
            start,
            end,
            days,
            by_half_hour,
        })
    }

    pub fn by_week(&self) -> bool {
        self.days > MOST_SINGLE_DAYS && !self.by_half_hour
    }

    /// The first day of the second half, to compare it with the first.
    pub fn middle(&self) -> String {
        key(before(self.end, self.days / 2).date())
    }
}

/// `instant`, so many days before.
pub(super) fn before(instant: NaiveDateTime, days: i64) -> NaiveDateTime {
    instant
        .checked_sub_days(Days::new(days.unsigned_abs()))
        .unwrap_or(instant)
}

/// A date as the pages send it, in UTC: a day, a day and an hour, with or
/// without its offset.
fn instant(sent: &str) -> Result<NaiveDateTime, Failure> {
    if let Ok(instant) = DateTime::parse_from_rfc3339(sent) {
        return Ok(instant.naive_utc());
    }
    ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|form| NaiveDateTime::parse_from_str(sent, form).ok())
        .or_else(|| day_of_key(sent).map(|day| day.and_time(NaiveTime::MIN)))
        .ok_or_else(|| Failure::Refused(StatusCode::BAD_REQUEST, Value::Null))
}
