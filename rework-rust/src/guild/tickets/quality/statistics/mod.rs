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
use runique::chrono::{NaiveDate, TimeDelta};
use runique::chrono_tz::Tz;
use runique::{prelude::*, translation::t};

use crate::enter;
use agents::agents_shown;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use durations::{InOrder, average, day_of, durations, median, minutes_between, start_of};
use guild_core::access::InGuild;
use guild_members::member_file::member_profile::reading_zone;
use queue::{Delays, backlog};
use ticket_reads::{active_now, closed_since, objectives, opened_since, ratings_since};

pub(crate) use service_clock::{Clock, ClockState, Objectives, Ticket, clock};

const USUAL_DAYS: f64 = 30.0;

const DAYS: (f64, f64) = (7.0, 90.0);

const MOST_AGENTS: usize = 30;

const MOST_TAGS: usize = 20;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    days: String,
    /// The reader's time zone; the server's when it doesn't exist.
    tz: String,
}

/// What happened over one period: the tickets opened, when those closed were opened and
/// closed, and the ratings.
struct Period<'a> {
    opened: Vec<&'a Ticket>,
    closed: Vec<(NaiveDateTime, NaiveDateTime)>,
    ratings: Vec<(i32, NaiveDateTime)>,
}

impl Period<'_> {
    fn satisfaction(&self) -> Option<f64> {
        let notes: Vec<f64> = self
            .ratings
            .iter()
            .map(|(note, _)| f64::from(*note))
            .collect();
        average(&notes)
    }

    /// The median time the tickets opened took to get to `done_at`.
    fn median_to(&self, done_at: fn(&Ticket) -> Option<NaiveDateTime>) -> Option<f64> {
        let lasted: Vec<f64> = self
            .opened
            .iter()
            .filter_map(|ticket| Some(minutes_between(ticket.created_at, done_at(ticket)?)))
            .collect();
        median(&lasted)
    }

    fn in_short(&self) -> StatisticsPrevious {
        StatisticsPrevious {
            created: self.opened.len(),
            closed: self.closed.len(),
            first_response_median: self.median_to(|ticket| ticket.first_response_at),
            resolution_median: self.median_to(|ticket| ticket.closed_at),
            satisfaction: self.satisfaction(),
        }
    }

    /// How many ratings of each note, from one to five.
    fn distribution(&self) -> [u32; 5] {
        let mut distribution = [0_u32; 5];
        for (note, _) in &self.ratings {
            if (1..=5).contains(note) {
                distribution[(*note - 1) as usize] += 1;
            }
        }
        distribution
    }

    fn unanswered(&self) -> StatisticsUnanswered {
        let reminders = self.opened.iter().map(|ticket| ticket.staff_reminders);
        StatisticsUnanswered {
            tickets: reminders.clone().filter(|sent| *sent > 0).count(),
            reminders: reminders.map(i64::from).sum(),
        }
    }

    /// Counts, medians and averages day by day, in the order of `days`, which follow
    /// one another.
    fn by_day(&self, zone: Tz, days: &[NaiveDate]) -> ShownDailyCurves {
        let place_of = |at: NaiveDateTime| {
            let after = (day_of(zone, at) - *days.first()?).num_days();
            usize::try_from(after)
                .ok()
                .filter(|place| *place < days.len())
        };
        let buckets = || vec![Vec::<f64>::new(); days.len()];
        let mut opened_count = vec![0_u32; days.len()];
        let mut closed_count = vec![0_u32; days.len()];
        let (mut first_responses, mut resolutions, mut notes) = (buckets(), buckets(), buckets());

        for ticket in &self.opened {
            let Some(place) = place_of(ticket.created_at) else {
                continue;
            };
            opened_count[place] += 1;
            if let Some(answered_at) = ticket.first_response_at {
                first_responses[place].push(minutes_between(ticket.created_at, answered_at));
            }
        }
        for (created_at, closed_at) in &self.closed {
            if let Some(place) = place_of(*closed_at) {
                closed_count[place] += 1;
                resolutions[place].push(minutes_between(*created_at, *closed_at));
            }
        }
        for (note, created_at) in &self.ratings {
            if let Some(place) = place_of(*created_at) {
                notes[place].push(f64::from(*note));
            }
        }

        let each = |buckets: &[Vec<f64>], sum_up: fn(&[f64]) -> Option<f64>| {
            buckets.iter().map(|values| sum_up(values)).collect()
        };
        ShownDailyCurves {
            created: opened_count,
            closed: closed_count,
            first_response: each(&first_responses, median),
            resolution: each(&resolutions, median),
            satisfaction: each(&notes, average),
        }
    }
}

/// How many days the period lasts, as asked.
fn span_of(asked: &str) -> usize {
    let wanted = asked.trim().parse::<f64>().ok();
    let wanted = wanted
        .filter(|days| days.is_finite() && days.trunc() != 0.0)
        .unwrap_or(USUAL_DAYS);
    wanted.trunc().clamp(DAYS.0, DAYS.1) as usize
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

    let span = span_of(&asked.days);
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

    let (opened_now, opened_earlier) = opened.iter().partition(|ticket| ticket.created_at >= since);
    let (closed_now, closed_earlier) = closed
        .into_iter()
        .partition(|(_, closed_at)| *closed_at >= since);
    let (ratings_now, ratings_earlier) = ratings
        .iter()
        .map(|(note, _, created_at)| (*note, *created_at))
        .partition(|(_, created_at)| *created_at >= since);
    let current = Period {
        opened: opened_now,
        closed: closed_now,
        ratings: ratings_now,
    };
    let earlier = Period {
        opened: opened_earlier,
        closed: closed_earlier,
        ratings: ratings_earlier,
    };

    let delays = Delays::of(&current.opened, &objectives, now);
    let curves = current.by_day(zone, days);
    Ok(Json(StatisticsAnswer {
        window: StatisticsWindow {
            days: span,
            from: IsoDate(since),
            to: IsoDate(now),
        },
        previous: earlier.in_short(),
        timezone: zone.name(),
        volume: StatisticsVolume {
            created: current.opened.len(),
            closed: current.closed.len(),
            by_day: volume_by_day(days, &curves),
        },
        daily: StatisticsDaily {
            dates: days,
            current: curves,
            previous: earlier.by_day(zone, earlier_days),
        },
        first_response: delays.first_response(),
        resolution: delays.resolution(),
        sla: delays.objectives_kept(&objectives),
        satisfaction: StatisticsSatisfaction {
            average: current.satisfaction(),
            count: current.ratings.len(),
            distribution: current.distribution(),
        },
        backlog: backlog(&active, &objectives, now),
        unanswered: current.unanswered(),
        agents: agents_shown(&current.opened, &active, &ratings, since),
        by_type: by_type(&current.opened, &t("dashboard.th_type_none")),
        by_tag: by_tag(&current.opened),
    })
    .into_response())
}

fn volume_by_day(days: &[NaiveDate], curves: &ShownDailyCurves) -> Vec<VolumeOfDay> {
    let counts = curves.created.iter().zip(&curves.closed);
    days.iter()
        .zip(counts)
        .map(|(date, (created, closed))| VolumeOfDay {
            date: *date,
            created: *created,
            closed: *closed,
        })
        .collect()
}

/// The tickets without a type are listed under a name of ours.
fn by_type<'a>(opened: &[&'a Ticket], untyped: &'a str) -> Vec<ListedByType<'a>> {
    let mut types: InOrder<(usize, Vec<f64>)> = InOrder::new();
    for ticket in opened.iter().copied() {
        let (count, lasted) = types.entry(ticket.type_label.as_deref().unwrap_or(untyped));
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
        .into_iter()
        .map(|(label, (count, lasted))| ListedByType {
            label,
            count,
            resolution: durations(&lasted),
        })
        .collect()
}

fn by_tag<'a>(opened: &[&'a Ticket]) -> Vec<ListedByTag<'a>> {
    let mut tags: InOrder<usize> = InOrder::new();
    for ticket in opened.iter().copied() {
        for tag in &ticket.tags {
            *tags.entry(tag) += 1;
        }
    }
    tags.entries.sort_by(|(_, one), (_, other)| other.cmp(one));
    tags.entries
        .into_iter()
        .take(MOST_TAGS)
        .map(|(tag, count)| ListedByTag { tag, count })
        .collect()
}
