//! `GET /tickets/stats?days=&tz=`: how the support performs. Volume by day,
//! time to the first answer and to the resolution, service objectives,
//! satisfaction, the queue as it is now, then the same by staff member, by
//! type and by tag.
//!
//! Medians and 90th percentiles instead of averages: an average hides the
//! forgotten tickets, the 90th percentile shows them.
use chrono::{NaiveDate, NaiveTime, Offset, TimeDelta, TimeZone};
use chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::{
        guild,
        ticket::{self, TicketStatus},
        ticket_satisfaction as rating,
    },
    guild::{access::InGuild, members::member_profile::reading_zone},
};

/// The tickets a period reads at most.
const MOST_TICKETS: u64 = 20_000;
const USUAL_DAYS: f64 = 30.0;
const DAYS: (f64, f64) = (7.0, 90.0);
/// The share of the delay left under which a ticket is at risk.
const AT_RISK_SHARE: f64 = 0.25;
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

/// What the statistics read of a ticket.
#[derive(Default)]
pub(super) struct Ticket {
    pub status: Option<TicketStatus>,
    pub created_at: NaiveDateTime,
    pub(super) first_response_at: Option<NaiveDateTime>,
    pub(super) first_responder_id: Option<String>,
    pub(super) closed_at: Option<NaiveDateTime>,
    pub(super) claimed_by_id: Option<String>,
    pub(super) claimed_by_name: Option<String>,
    pub(super) type_label: Option<String>,
    pub(super) tags: Vec<String>,
    pub last_member_message_at: Option<NaiveDateTime>,
    pub last_staff_message_at: Option<NaiveDateTime>,
    pub(super) staff_reminders: i32,
}

impl Ticket {
    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            Some(TicketStatus::Open | TicketStatus::Claimed)
        )
    }

    /// Whether the staff owes the next message.
    pub fn waits_for_staff(&self) -> bool {
        self.is_active()
            && match (self.last_member_message_at, self.last_staff_message_at) {
                (_, None) => true,
                (Some(member), Some(staff)) => member > staff,
                (None, Some(_)) => false,
            }
    }
}

/// The delays the server promised, `None` for one it didn't set.
pub(super) struct Objectives {
    pub first_response: Option<TimeDelta>,
    pub resolution: Option<TimeDelta>,
}

impl Objectives {
    /// From the settings of the server, where zero is none too.
    pub fn of(minutes: Option<i32>, hours: Option<i32>) -> Self {
        Self {
            first_response: minutes
                .filter(|minutes| *minutes != 0)
                .map(|minutes| TimeDelta::minutes(i64::from(minutes))),
            resolution: hours
                .filter(|hours| *hours != 0)
                .map(|hours| TimeDelta::hours(i64::from(hours))),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum ClockState {
    Met,
    Breached,
    AtRisk,
    Running,
}

/// Where a ticket stands against one objective.
#[derive(Clone, Copy)]
pub(super) struct Clock {
    pub state: ClockState,
    /// When the delay runs out.
    pub due: NaiveDateTime,
    is_done: bool,
}

impl Clock {
    /// Whether the objective is settled: kept or missed, no longer running.
    fn is_measured(self) -> bool {
        matches!(self.state, ClockState::Met | ClockState::Breached)
    }
}

/// `None` for a ticket closed before the delay ran out: nothing to measure.
pub(super) fn clock(
    ticket: &Ticket,
    budget: Option<TimeDelta>,
    done_at: Option<NaiveDateTime>,
    now: NaiveDateTime,
) -> Option<Clock> {
    // A request waiting for approval, or for a place on the server, hasn't
    // started to count: the staff has nowhere to answer.
    let waits = matches!(
        ticket.status,
        Some(TicketStatus::Pending | TicketStatus::Queued | TicketStatus::Rejected)
    );
    let budget = budget.filter(|_| !waits)?;
    let due = ticket.created_at + budget;
    if let Some(done_at) = done_at {
        let state = if done_at <= due {
            ClockState::Met
        } else {
            ClockState::Breached
        };
        return Some(Clock {
            state,
            due,
            is_done: true,
        });
    }
    if !ticket.is_active() {
        return None;
    }
    let left = (due - now).num_milliseconds() as f64;
    let state = if left < 0.0 {
        ClockState::Breached
    } else if left < budget.num_milliseconds() as f64 * AT_RISK_SHARE {
        ClockState::AtRisk
    } else {
        ClockState::Running
    };
    Some(Clock {
        state,
        due,
        is_done: false,
    })
}

/// The day of an instant in the reader's time zone.
fn day_of(zone: Tz, at: NaiveDateTime) -> NaiveDate {
    zone.from_utc_datetime(&at).date_naive()
}

/// The instant a day starts in the time zone. The offset is read again at the
/// instant found: on the day the clocks change, midnight hasn't noon's.
fn start_of(zone: Tz, day: NaiveDate) -> NaiveDateTime {
    let utc_midnight = day.and_time(NaiveTime::MIN);
    let ahead = |at: NaiveDateTime| {
        let seconds = zone.offset_from_utc_datetime(&at).fix().local_minus_utc();
        TimeDelta::seconds(i64::from(seconds))
    };
    let guess = utc_midnight - ahead(utc_midnight);
    utc_midnight - ahead(guess)
}

fn minutes_between(from: NaiveDateTime, to: NaiveDateTime) -> f64 {
    ((to - from).num_milliseconds() as f64 / 60_000.0).max(0.0)
}

fn rounded(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// A quantile by linear interpolation, `None` without any value.
fn quantile(values: &[f64], share: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let place = (sorted.len() - 1) as f64 * share;
    let (lower, upper) = (place.floor() as usize, place.ceil() as usize);
    let value = sorted[lower] + (sorted[upper] - sorted[lower]) * (place - lower as f64);
    Some(rounded(value))
}

/// Durations in minutes summed up: how many, the median, the 90th percentile.
fn durations(minutes: &[f64]) -> Value {
    json!({
        "count": minutes.len(),
        "median": quantile(minutes, 0.5),
        "p90": quantile(minutes, 0.9),
    })
}

fn average(ratings: &[f64]) -> Option<f64> {
    (!ratings.is_empty()).then(|| rounded(ratings.iter().sum::<f64>() / ratings.len() as f64))
}

/// A percentage with one decimal, `None` when nothing was measured.
fn share_kept(kept: usize, measured: usize) -> Option<f64> {
    (measured > 0).then(|| (kept as f64 / measured as f64 * 1000.0).round() / 10.0)
}

/// Entries under a name, in the order they first came: ties keep it once
/// sorted, as the page expects.
struct InOrder<T> {
    places: HashMap<String, usize>,
    entries: Vec<(String, T)>,
}

impl<T: Default> InOrder<T> {
    fn new() -> Self {
        Self {
            places: HashMap::new(),
            entries: Vec::new(),
        }
    }

    fn entry(&mut self, name: &str) -> &mut T {
        let place = match self.places.get(name) {
            Some(place) => *place,
            None => {
                self.places.insert(name.to_string(), self.entries.len());
                self.entries.push((name.to_string(), T::default()));
                self.entries.len() - 1
            }
        };
        &mut self.entries[place].1
    }
}

/// What a member of the staff handled over the period.
#[derive(Default)]
struct Agent {
    name: Option<String>,
    handled: usize,
    closed: usize,
    unanswered: usize,
    first_responses: Vec<f64>,
    resolutions: Vec<f64>,
}

/// Counts, medians and averages day by day, in the order of `days`.
fn by_day(
    zone: Tz,
    days: &[NaiveDate],
    opened: &[&Ticket],
    closed: &[(NaiveDateTime, NaiveDateTime)],
    ratings: &[(i32, NaiveDateTime)],
) -> Value {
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
    json!({
        "created": opened_count,
        "closed": closed_count,
        "firstResponse": medians(&first_responses),
        "resolution": medians(&resolutions),
        "satisfaction": notes.iter().map(|values| average(values)).collect::<Vec<_>>(),
    })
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

    // Delays and objectives.
    let mut first_responses: Vec<f64> = Vec::new();
    let mut resolutions: Vec<f64> = Vec::new();
    let (mut answers_measured, mut answers_kept) = (0, 0);
    let (mut resolutions_measured, mut resolutions_kept) = (0, 0);
    for ticket in &opened_now {
        if let Some(answered_at) = ticket.first_response_at {
            first_responses.push(minutes_between(ticket.created_at, answered_at));
        }
        if let Some(closed_at) = ticket.closed_at {
            resolutions.push(minutes_between(ticket.created_at, closed_at));
        }
        let answer = clock(
            ticket,
            objectives.first_response,
            ticket.first_response_at,
            now,
        );
        if let Some(answer) = answer.filter(|clock| clock.is_measured()) {
            answers_measured += 1;
            answers_kept += usize::from(answer.state == ClockState::Met);
        }
        let resolution = clock(ticket, objectives.resolution, ticket.closed_at, now);
        if let Some(resolution) = resolution.filter(|clock| clock.is_measured()) {
            resolutions_measured += 1;
            resolutions_kept += usize::from(resolution.state == ClockState::Met);
        }
    }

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

    // The queue as it is now. A first answer that came late counts in the
    // share of objectives kept, not here: only what asks for an action does.
    let mut breached = 0;
    for ticket in &active {
        let answer = clock(
            ticket,
            objectives.first_response,
            ticket.first_response_at,
            now,
        );
        let resolution = clock(ticket, objectives.resolution, ticket.closed_at, now);
        let answer_is_late =
            answer.is_some_and(|clock| clock.state == ClockState::Breached && !clock.is_done);
        let resolution_is_late =
            resolution.is_some_and(|clock| clock.state == ClockState::Breached);
        breached += usize::from(answer_is_late || resolution_is_late);
    }
    let waiting_staff = active
        .iter()
        .filter(|ticket| ticket.waits_for_staff())
        .count();
    let unassigned = active
        .iter()
        .filter(|ticket| {
            ticket.status == Some(TicketStatus::Open) && ticket.claimed_by_id.is_none()
        })
        .count();
    let oldest = active.iter().map(|ticket| ticket.created_at).min();

    // By member of the staff.
    let mut agents: InOrder<Agent> = InOrder::new();
    for ticket in &opened_now {
        if let Some(claimed_by) = ticket.claimed_by_id.as_deref() {
            let agent = agents.entry(claimed_by);
            if agent.name.is_none() {
                agent.name.clone_from(&ticket.claimed_by_name);
            }
            agent.handled += 1;
            agent.unanswered += usize::from(ticket.staff_reminders > 0);
            if let Some(closed_at) = ticket.closed_at {
                agent.closed += 1;
                agent
                    .resolutions
                    .push(minutes_between(ticket.created_at, closed_at));
            }
        }
        if let (Some(responder), Some(answered_at)) = (
            ticket.first_responder_id.as_deref(),
            ticket.first_response_at,
        ) {
            let agent = agents.entry(responder);
            if agent.name.is_none() && ticket.claimed_by_id.as_deref() == Some(responder) {
                agent.name.clone_from(&ticket.claimed_by_name);
            }
            agent
                .first_responses
                .push(minutes_between(ticket.created_at, answered_at));
        }
    }
    let mut notes_by_staff: HashMap<&str, Vec<f64>> = HashMap::new();
    for (note, staff_id, created_at) in &ratings {
        if let Some(staff_id) = staff_id.as_deref().filter(|id| !id.is_empty())
            && *created_at >= since
        {
            notes_by_staff
                .entry(staff_id)
                .or_default()
                .push(f64::from(*note));
        }
    }
    let mut open_by_staff: HashMap<&str, usize> = HashMap::new();
    for claimed_by in active
        .iter()
        .filter_map(|ticket| ticket.claimed_by_id.as_deref())
    {
        *open_by_staff.entry(claimed_by).or_default() += 1;
    }
    agents.entries.sort_by(|(_, one), (_, other)| {
        other
            .handled
            .cmp(&one.handled)
            .then(other.first_responses.len().cmp(&one.first_responses.len()))
    });
    let agents: Vec<Value> = agents
        .entries
        .iter()
        .take(MOST_AGENTS)
        .map(|(user_id, agent)| {
            let own = notes_by_staff
                .get(user_id.as_str())
                .map_or(&[][..], Vec::as_slice);
            json!({
                "userId": user_id,
                "name": agent.name.as_deref().unwrap_or(user_id.as_str()),
                "handled": agent.handled,
                "closed": agent.closed,
                "firstResponse": durations(&agent.first_responses),
                "resolution": durations(&agent.resolutions),
                "rating": average(own),
                "ratings": own.len(),
                "openNow": open_by_staff.get(user_id.as_str()).copied().unwrap_or(0),
                "unanswered": agent.unanswered,
            })
        })
        .collect();

    // By type and by tag.
    let mut types: InOrder<(usize, Vec<f64>)> = InOrder::new();
    let mut tags: InOrder<usize> = InOrder::new();
    for ticket in &opened_now {
        let (count, lasted) = types.entry(ticket.type_label.as_deref().unwrap_or(NO_TYPE));
        *count += 1;
        if let Some(closed_at) = ticket.closed_at {
            lasted.push(minutes_between(ticket.created_at, closed_at));
        }
        for tag in &ticket.tags {
            *tags.entry(tag) += 1;
        }
    }
    types
        .entries
        .sort_by_key(|(_, counted)| std::cmp::Reverse(counted.0));
    tags.entries.sort_by(|(_, one), (_, other)| other.cmp(one));

    let day_key = |day: &NaiveDate| day.format("%Y-%m-%d").to_string();
    let volume_by_day: Vec<Value> = days
        .iter()
        .map(|day| {
            let opened = opened_now
                .iter()
                .filter(|ticket| day_of(zone, ticket.created_at) == *day);
            let closed = closed_now
                .iter()
                .filter(|(_, closed_at)| day_of(zone, *closed_at) == *day);
            json!({ "date": day_key(day), "created": opened.count(), "closed": closed.count() })
        })
        .collect();
    let minutes_to =
        |tickets: &[&Ticket], done_at: fn(&Ticket) -> Option<NaiveDateTime>| -> Vec<f64> {
            tickets
                .iter()
                .filter_map(|ticket| Some(minutes_between(ticket.created_at, done_at(ticket)?)))
                .collect()
        };
    let minutes_of = |delay: Option<TimeDelta>| delay.map(|delay| delay.num_minutes());

    Ok(Json(json!({
        "window": { "days": span, "from": iso_date(&since), "to": iso_date(&now) },
        "daily": {
            "dates": days.iter().map(day_key).collect::<Vec<_>>(),
            "current": by_day(zone, days, &opened_now, &closed_now, &ratings_now),
            // Day for day under the current period, as the dotted line of
            // the analytics.
            "previous": by_day(zone, earlier_days, &opened_earlier, &closed_earlier, &ratings_earlier),
        },
        "previous": {
            "created": opened_earlier.len(),
            "closed": closed_earlier.len(),
            "firstResponseMedian": quantile(&minutes_to(&opened_earlier, |ticket| ticket.first_response_at), 0.5),
            "resolutionMedian": quantile(&minutes_to(&opened_earlier, |ticket| ticket.closed_at), 0.5),
            "satisfaction": average(&notes(&ratings_earlier)),
        },
        "timezone": zone.name(),
        "volume": {
            "created": opened_now.len(),
            "closed": closed_now.len(),
            "byDay": volume_by_day,
        },
        "firstResponse": durations(&first_responses),
        "resolution": durations(&resolutions),
        "sla": {
            "configured": objectives.first_response.is_some() || objectives.resolution.is_some(),
            "firstResponseMinutes": minutes_of(objectives.first_response),
            "resolutionHours": objectives.resolution.map(|delay| delay.num_hours()),
            "firstResponseMet": share_kept(answers_kept, answers_measured),
            "resolutionMet": share_kept(resolutions_kept, resolutions_measured),
        },
        "satisfaction": {
            "average": average(&notes(&ratings_now)),
            "count": ratings_now.len(),
            "distribution": distribution,
        },
        "backlog": {
            "active": active.len(),
            "unassigned": unassigned,
            "waitingStaff": waiting_staff,
            "breached": breached,
            "oldestActiveAt": oldest.as_ref().map(iso_date),
        },
        "unanswered": {
            "tickets": opened_now.iter().filter(|ticket| ticket.staff_reminders > 0).count(),
            "reminders": opened_now.iter().map(|ticket| i64::from(ticket.staff_reminders)).sum::<i64>(),
        },
        "agents": agents,
        "byType": types.entries.iter().map(|(label, (count, lasted))| {
            json!({ "label": label, "count": count, "resolution": durations(lasted) })
        }).collect::<Vec<_>>(),
        "byTag": tags.entries.iter().take(MOST_TAGS).map(|(tag, count)| {
            json!({ "tag": tag, "count": count })
        }).collect::<Vec<_>>(),
    }))
    .into_response())
}

/// The delays the server set for its support. They are its own, even inside
/// a network.
async fn objectives(db: &ADb, guild_id: &str) -> Result<Objectives, DbErr> {
    let set = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::TicketSlaFirstResponseMinutes,
            guild::Column::TicketSlaResolutionHours,
        ])
        .into_tuple::<(Option<i32>, Option<i32>)>()
        .one(db)
        .await?;
    let (minutes, hours) = set.unwrap_or_default();
    Ok(Objectives::of(minutes, hours))
}

/// The tickets opened since `since`, without the requests still waiting for
/// approval and those refused.
async fn opened_since(db: &ADb, data_id: &str, since: NaiveDateTime) -> Result<Vec<Ticket>, DbErr> {
    type Row = (
        TicketStatus,
        NaiveDateTime,
        Option<NaiveDateTime>,
        Option<String>,
        Option<NaiveDateTime>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<Vec<String>>,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
        i32,
    );
    let rows = ticket::Entity::find()
        .select_only()
        .columns([
            ticket::Column::Status,
            ticket::Column::CreatedAt,
            ticket::Column::FirstResponseAt,
            ticket::Column::FirstResponderId,
            ticket::Column::ClosedAt,
            ticket::Column::ClaimedById,
            ticket::Column::ClaimedByName,
            ticket::Column::TicketTypeLabel,
            ticket::Column::Tags,
            ticket::Column::LastMemberMessageAt,
            ticket::Column::LastStaffMessageAt,
            ticket::Column::StaffReminderCount,
        ])
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::CreatedAt.gte(since))
        .filter(ticket::Column::Status.ne(TicketStatus::Pending))
        .filter(ticket::Column::Status.ne(TicketStatus::Rejected))
        .limit(MOST_TICKETS)
        .into_tuple::<Row>()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| Ticket {
            status: Some(row.0),
            created_at: row.1,
            first_response_at: row.2,
            first_responder_id: row.3,
            closed_at: row.4,
            claimed_by_id: row.5,
            claimed_by_name: row.6,
            type_label: row.7,
            tags: row.8.unwrap_or_default(),
            last_member_message_at: row.9,
            last_staff_message_at: row.10,
            staff_reminders: row.11,
        })
        .collect())
}

/// When the tickets closed since `since` were opened, and closed.
async fn closed_since(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
) -> Result<Vec<(NaiveDateTime, NaiveDateTime)>, DbErr> {
    let rows = ticket::Entity::find()
        .select_only()
        .columns([ticket::Column::CreatedAt, ticket::Column::ClosedAt])
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(ticket::Column::ClosedAt.gte(since))
        .limit(MOST_TICKETS)
        .into_tuple::<(NaiveDateTime, Option<NaiveDateTime>)>()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(created_at, closed_at)| Some((created_at, closed_at?)))
        .collect())
}

/// The tickets the staff is working on.
async fn active_now(db: &ADb, data_id: &str) -> Result<Vec<Ticket>, DbErr> {
    type Row = (
        TicketStatus,
        NaiveDateTime,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
        Option<String>,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
    );
    let active = Condition::any()
        .add(ticket::Column::Status.eq(TicketStatus::Open))
        .add(ticket::Column::Status.eq(TicketStatus::Claimed));
    let rows = ticket::Entity::find()
        .select_only()
        .columns([
            ticket::Column::Status,
            ticket::Column::CreatedAt,
            ticket::Column::FirstResponseAt,
            ticket::Column::ClosedAt,
            ticket::Column::ClaimedById,
            ticket::Column::LastMemberMessageAt,
            ticket::Column::LastStaffMessageAt,
        ])
        .filter(ticket::Column::GuildId.eq(data_id))
        .filter(active)
        .limit(MOST_TICKETS)
        .into_tuple::<Row>()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|row| Ticket {
            status: Some(row.0),
            created_at: row.1,
            first_response_at: row.2,
            closed_at: row.3,
            claimed_by_id: row.4,
            last_member_message_at: row.5,
            last_staff_message_at: row.6,
            ..Default::default()
        })
        .collect())
}

/// The notes members gave since `since`, with the staff member each is for.
async fn ratings_since(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
) -> Result<Vec<(i32, Option<String>, NaiveDateTime)>, DbErr> {
    rating::Entity::find()
        .select_only()
        .columns([
            rating::Column::Rating,
            rating::Column::StaffId,
            rating::Column::CreatedAt,
        ])
        .filter(rating::Column::GuildId.eq(data_id))
        .filter(rating::Column::CreatedAt.gte(since))
        .limit(MOST_TICKETS)
        .into_tuple()
        .all(db)
        .await
}
