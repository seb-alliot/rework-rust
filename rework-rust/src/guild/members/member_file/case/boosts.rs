//! The boosts of the member: since when, and the periods gone by.
// Bot: boostService.ts, `getMemberBoostStats`.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::now;
use base_writing::format::IsoDate;
use entities_progression::boost_event::{Column, Entity};

const READ: u64 = 500;
const SHOWN: usize = 20;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Boosts {
    boosting_since: Option<IsoDate>,
    total_days: i64,
    period_count: usize,
    periods: Vec<ShownPeriod>,
}

#[derive(Serialize)]
struct ShownPeriod {
    start: IsoDate,
    end: Option<IsoDate>,
    days: i64,
}

struct Period {
    start: NaiveDateTime,
    end: Option<NaiveDateTime>,
}

impl Period {
    fn days(&self, now: NaiveDateTime) -> f64 {
        const DAY_SECONDS: f64 = 86_400.0;

        let lasted = self.end.unwrap_or(now) - self.start;
        (lasted.num_seconds() as f64 / DAY_SECONDS).max(0.0)
    }
}

/// A start or a stop: what it is, since when they boosted, and when it was noted.
pub(super) type Event = (String, Option<NaiveDateTime>, NaiveDateTime);

pub(super) async fn read(db: &ADb, guild_id: &str, user_id: &str) -> Result<Vec<Event>, DbErr> {
    search!(Entity => GuildId eq guild_id, UserId eq user_id, asc CreatedAt)
        .into_select()
        .limit(READ)
        .select_only()
        .columns([Column::Kind, Column::BoostingSince, Column::CreatedAt])
        .into_tuple()
        .all(db)
        .await
}

pub(super) fn shown(events: Vec<Event>, live_since: Option<NaiveDateTime>) -> Boosts {
    let now = now();
    let periods = periods(events, live_since, now);
    let days: f64 = periods.iter().map(|period| period.days(now)).sum();
    let latest = periods.iter().rev().take(SHOWN);
    Boosts {
        boosting_since: live_since.map(IsoDate),
        total_days: days.round() as i64,
        period_count: periods.len(),
        periods: latest
            .map(|period| ShownPeriod {
                start: IsoDate(period.start),
                end: period.end.map(IsoDate),
                days: period.days(now).round() as i64,
            })
            .collect(),
    }
}

/// From the first; the last has no end while they boost.
fn periods(
    events: Vec<Event>,
    live_since: Option<NaiveDateTime>,
    now: NaiveDateTime,
) -> Vec<Period> {
    /// Discord writes a date more finely than the database keeps it.
    const SAME: TimeDelta = TimeDelta::seconds(1);

    let mut periods: Vec<Period> = Vec::new();
    let mut is_open = false;
    for (kind, since, noted_at) in events {
        let start = since.unwrap_or(noted_at);
        let ended = periods.last_mut().filter(|_| is_open);
        match kind.as_str() {
            "START" => {
                if let Some(before) = ended {
                    before.end = Some(noted_at);
                }
                periods.push(Period { start, end: None });
                is_open = true;
            }
            "STOP" => {
                match ended {
                    Some(before) => before.end = Some(noted_at),
                    None => periods.push(Period {
                        start,
                        end: Some(noted_at),
                    }),
                }
                is_open = false;
            }
            _ => {}
        }
    }
    let open = periods.last_mut().filter(|_| is_open);
    match (live_since, open) {
        // They no longer boost, though nothing noted it.
        (None, Some(open)) => open.end = Some(now),
        (Some(since), Some(open)) if (open.start - since).abs() < SAME => {}
        (Some(since), open) => {
            if let Some(open) = open {
                open.end = Some(since);
            }
            // Boosting since before the bot noted it.
            periods.push(Period {
                start: since,
                end: None,
            });
        }
        (None, None) => {}
    }
    periods
}
