//! `GET /tickets/stats?days=&tz=`: how the support performs. Volume by day,
//! time to the first answer and to the resolution, service objectives,
//! satisfaction, the queue as it is now, then the same by staff member, by
//! type and by tag.
//!
//! Medians and 90th percentiles instead of averages: an average hides the
//! forgotten tickets, the 90th percentile shows them.
mod agents;
mod answers;
mod durations;
mod queue;
mod service_clock;
mod ticket_reads;

pub use answers::*;
use chrono::{NaiveDate, TimeDelta};
use chrono_tz::Tz;
use runique::prelude::*;

use crate::enter;
use agents::agents_shown;
use base::common::{web::response::Failure, writing::format::iso_date};
use durations::{InOrder, average, day_of, durations, minutes_between, quantile, start_of};
use guild_core::access::InGuild;
use guild_members::member_file::member_profile::reading_zone;
use queue::{Delays, backlog};
use ticket_reads::{active_now, closed_since, objectives, opened_since, ratings_since};

pub(crate) use service_clock::{Clock, ClockState, Objectives, Ticket, clock};

const USUAL_DAYS: f64 = 30.0;

const DAYS: (f64, f64) = (7.0, 90.0);

const MOST_AGENTS: usize = 30;

const MOST_TAGS: usize = 20;

const NO_TYPE: &str = "Sans type";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    days: String,
    /// The reader's time zone; the server's when it doesn't exist.
    tz: String,
}

/// Counts, medians and averages day by day, in the order of `days`.
fn by_day(
    zone: Tz,
    days: &[NaiveDate],
    opened: &[&Ticket],
    closed: &[(NaiveDateTime, NaiveDateTime)],
    ratings: &[(i32, NaiveDateTime)],
) -> ShownDailyCurves {
    let place_of = |at: NaiveDateTime| {
        let day = day_of(zone, at);
        days.iter().position(|known| *known == day)
    };
    let buckets = || vec![Vec::<f64>::new(); days.len()];
    let mut opened_count = vec![0_u32; days.len()];
    let mut closed_count = vec![0_u32; days.len()];
    let (mut first_responses, mut resolutions, mut notes) = (buckets(), buckets(), buckets());

    for ticket in opened {
        let Some(place) = place_of(ticket.created_at) else {
            continue;
        };
        opened_count[place] += 1;
        if let Some(answered_at) = ticket.first_response_at {
            first_responses[place].push(minutes_between(ticket.created_at, answered_at));
        }
    }
    for (created_at, closed_at) in closed {
        if let Some(place) = place_of(*closed_at) {
            closed_count[place] += 1;
            resolutions[place].push(minutes_between(*created_at, *closed_at));
        }
    }
    for (note, created_at) in ratings {
        if let Some(place) = place_of(*created_at) {
            notes[place].push(f64::from(*note));
        }
    }

    let medians = |buckets: &[Vec<f64>]| -> Vec<Option<f64>> {
        buckets.iter().map(|values| quantile(values, 0.5)).collect()
    };
    ShownDailyCurves {
        created: opened_count,
        closed: closed_count,
        first_response: medians(&first_responses),
        resolution: medians(&resolutions),
        satisfaction: notes
            .iter()
            .map(|values| average(values))
            .collect::<Vec<_>>(),
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let zone = reading_zone(db, &member.guild_id, &asked.tz).await?;
    let now = Utc::now().naive_utc();

    let wanted = asked.days.trim().parse::<f64>().ok();
    let wanted = wanted
        .filter(|days| days.is_finite() && days.trunc() != 0.0)
        .unwrap_or(USUAL_DAYS);
    let span = wanted.trunc().clamp(DAYS.0, DAYS.1) as usize;
    // The period is made of whole days of the time zone: a ticket counted in
    // the totals always falls in a day of the chart.
    let today = day_of(zone, now);
    let all_days: Vec<NaiveDate> = (0..2 * span)
        .rev()
        .map(|back| today - TimeDelta::days(back as i64))
        .collect();
    let (earlier_days, days) = all_days.split_at(span);
    let since = start_of(zone, days[0]);
    let earlier_since = start_of(zone, earlier_days[0]);

    let (objectives, opened, closed, active, ratings) = tokio::try_join!(
        objectives(db, &member.guild_id),
        opened_since(db, &data_id, earlier_since),
        closed_since(db, &data_id, earlier_since),
        active_now(db, &data_id),
        ratings_since(db, &data_id, earlier_since),
    )?;

    let (opened_now, opened_earlier): (Vec<&Ticket>, Vec<&Ticket>) =
        opened.iter().partition(|ticket| ticket.created_at >= since);
    let (closed_now, closed_earlier): (Vec<_>, Vec<_>) = closed
        .iter()
        .copied()
        .partition(|(_, closed_at)| *closed_at >= since);
    let (ratings_now, ratings_earlier): (Vec<_>, Vec<_>) = ratings
        .iter()
        .map(|(note, _, created_at)| (*note, *created_at))
        .partition(|(_, created_at)| *created_at >= since);

    let delays = Delays::of(&opened_now, &objectives, now);

    // Satisfaction.
    let mut distribution = [0_u32; 5];
    for (note, _) in &ratings_now {
        if (1..=5).contains(note) {
            distribution[(*note - 1) as usize] += 1;
        }
    }
    let notes = |ratings: &[(i32, NaiveDateTime)]| -> Vec<f64> {
        ratings.iter().map(|(note, _)| f64::from(*note)).collect()
    };

    let volume_by_day = volume_by_day(zone, days, &opened_now, &closed_now);
    let minutes_to =
        |tickets: &[&Ticket], done_at: fn(&Ticket) -> Option<NaiveDateTime>| -> Vec<f64> {
            tickets
                .iter()
                .filter_map(|ticket| Some(minutes_between(ticket.created_at, done_at(ticket)?)))
                .collect()
        };

    Ok(Json(StatisticsAnswer {
        window: StatisticsWindow {
            days: span,
            from: iso_date(&since),
            to: iso_date(&now),
        },
        daily: StatisticsDaily {
            dates: days.iter().map(day_key).collect::<Vec<_>>(),
            current: by_day(zone, days, &opened_now, &closed_now, &ratings_now),
            previous: by_day(
                zone,
                earlier_days,
                &opened_earlier,
                &closed_earlier,
                &ratings_earlier,
            ),
        },
        previous: StatisticsPrevious {
            created: opened_earlier.len(),
            closed: closed_earlier.len(),
            first_response_median: quantile(
                &minutes_to(&opened_earlier, |ticket| ticket.first_response_at),
                0.5,
            ),
            resolution_median: quantile(
                &minutes_to(&opened_earlier, |ticket| ticket.closed_at),
                0.5,
            ),
            satisfaction: average(&notes(&ratings_earlier)),
        },
        timezone: zone.name(),
        volume: StatisticsVolume {
            created: opened_now.len(),
            closed: closed_now.len(),
            by_day: volume_by_day,
        },
        first_response: delays.first_response(),
        resolution: delays.resolution(),
        sla: delays.objectives_kept(&objectives),
        satisfaction: StatisticsSatisfaction {
            average: average(&notes(&ratings_now)),
            count: ratings_now.len(),
            distribution,
        },
        backlog: backlog(&active, &objectives, now),
        unanswered: StatisticsUnanswered {
            tickets: opened_now
                .iter()
                .filter(|ticket| ticket.staff_reminders > 0)
                .count(),
            reminders: opened_now
                .iter()
                .map(|ticket| i64::from(ticket.staff_reminders))
                .sum::<i64>(),
        },
        agents: agents_shown(&opened_now, &active, &ratings, since),
        by_type: by_type(&opened_now),
        by_tag: by_tag(&opened_now),
    })
    .into_response())
}

fn day_key(day: &NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

fn volume_by_day(
    zone: Tz,
    days: &[NaiveDate],
    opened: &[&Ticket],
    closed: &[(NaiveDateTime, NaiveDateTime)],
) -> Vec<VolumeOfDay> {
    days.iter()
        .map(|day| {
            let opened = opened
                .iter()
                .filter(|ticket| day_of(zone, ticket.created_at) == *day);
            let closed = closed
                .iter()
                .filter(|(_, closed_at)| day_of(zone, *closed_at) == *day);
            VolumeOfDay {
                date: day_key(day),
                created: opened.count(),
                closed: closed.count(),
            }
        })
        .collect()
}

fn by_type(opened: &[&Ticket]) -> Vec<ListedByType> {
    let mut types: InOrder<(usize, Vec<f64>)> = InOrder::new();
    for ticket in opened {
        let (count, lasted) = types.entry(ticket.type_label.as_deref().unwrap_or(NO_TYPE));
        *count += 1;
        if let Some(closed_at) = ticket.closed_at {
            lasted.push(minutes_between(ticket.created_at, closed_at));
        }
    }
    types
        .entries
        .sort_by_key(|(_, counted)| std::cmp::Reverse(counted.0));
    types
        .entries
        .iter()
        .map(|(label, (count, lasted))| ListedByType {
            label: label.to_string(),
            count: *count,
            resolution: durations(lasted),
        })
        .collect()
}

fn by_tag(opened: &[&Ticket]) -> Vec<ListedByTag> {
    let mut tags: InOrder<usize> = InOrder::new();
    for ticket in opened {
        for tag in &ticket.tags {
            *tags.entry(tag) += 1;
        }
    }
    tags.entries.sort_by(|(_, one), (_, other)| other.cmp(one));
    tags.entries
        .iter()
        .take(MOST_TAGS)
        .map(|(tag, count)| ListedByTag {
            tag: tag.to_string(),
            count: *count,
        })
        .collect()
}
